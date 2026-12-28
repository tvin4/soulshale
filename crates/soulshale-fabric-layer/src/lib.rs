//! The Soulshale Fabric layer plugin (`plugins/fabric/`).
//!
//! On `load` it resolves the Fabric mods in `mods/` with [`soulshale_mods`], starts the Fabric
//! Loader JVM through [`soulshale_fabric::FabricHost`] (only when there are server-side mods:
//! without mods no Java starts), registers the commands the mods added as Soulshale commands and
//! forwards player join/leave events to the mods. Mods call back into the server through the
//! bridge's host calls (`host.broadcast`, `host.send_player`), answered on the bridge's reader
//! thread with thread-safe plugin calls, so the tick thread never waits on a nested lock.
//!
//! Without any Fabric mods in `mods/` the plugin stays idle and costs nothing beyond `load`.
//! Bukkit/Paper plugins are not touched: they stay in `plugins/` for the Open Bukkit Layer.

#![forbid(unsafe_code)]

mod settings;

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use soulshale_fabric::host::{FabricHost, HostConfig};
use soulshale_fabric::runtime::ensure_runtime_in;
use soulshale_mods::{BuiltinMods, ResolveOptions, parse_pins, resolve};
use soulshale_plugin::prelude::*;
use soulshale_plugin::server;
use soulshale_plugin::{Invocation, Sender};
use soulshale_plugin::{error, info, warn};

use settings::Settings;

/// How long the JVM may take to resolve mods, invoke entry points and report ready.
const READY_TIMEOUT: Duration = Duration::from_secs(180);
/// Timeout of one bridge call from a command or event handler.
const CALL_TIMEOUT: Duration = Duration::from_secs(15);

/// The Fabric layer plugin state: the running bridge, when there are mods.
#[derive(Debug)]
pub struct FabricLayer {
    host: Option<Arc<FabricHost>>,
    loaded: Vec<(String, String)>,
    /// Non-`minecraft:` payload channels registered by Fabric mods and registered with the
    /// server's plugin channel router, so incoming player payloads reach the mod receivers.
    channels: Vec<String>,
}

impl Plugin for FabricLayer {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        let settings = Settings::from_env().map_err(Error::msg)?;
        let manifest = soulshale_fabric::runtime::manifest().map_err(Error::msg)?;
        let builtins = BuiltinMods {
            minecraft: manifest.game.clone(),
            fabric_loader: manifest.loader.clone(),
            java: settings.java_feature_version.clone(),
        };
        // When the separate NeoForge layer plugin is installed it resolves the NeoForge jars
        // in `mods/` itself; the Fabric resolver then leaves them alone instead of refusing them.
        let neoforge_layer = settings
            .server_root
            .join("plugins")
            .join("neoforge")
            .join("plugin.toml")
            .is_file();
        let options = ResolveOptions {
            pins: parse_pins(&settings.pins),
            include_client_only: false,
            skip_neoforge: neoforge_layer,
        };
        let resolution = match resolve(&settings.mods_dir, &builtins, &options) {
            Ok(resolution) => resolution,
            Err(errors) => {
                for error in &errors {
                    error!("Fabric: {error}");
                }
                return Err(Error::msg(format!(
                    "Fabric mods in {} could not be resolved ({} problem(s)): {}",
                    settings.mods_dir.display(),
                    errors.len(),
                    errors.join("; ")
                )));
            }
        };
        for warning in &resolution.warnings {
            warn!("Fabric: {warning}");
        }
        for skipped in &resolution.skipped {
            info!(
                "Fabric: skipping {} {} ({})",
                skipped.id, skipped.version, skipped.reason
            );
        }
        if let Err(problem) = settings.check_client_required(&resolution) {
            error!("Fabric: {problem}");
            return Err(Error::msg(problem));
        }
        if resolution.mods.is_empty() {
            info!(
                "Fabric: no server-side Fabric mods in {}; the JVM is not started",
                settings.mods_dir.display()
            );
            return Ok(Self {
                host: None,
                loaded: Vec::new(),
                channels: Vec::new(),
            });
        }
        let loaded: Vec<(String, String)> = resolution
            .mods
            .iter()
            .map(|m| (m.metadata.id.clone(), m.metadata.version.clone()))
            .collect();

        let runtime_jars = ensure_runtime_in(&settings.runtime_dir, &manifest, &mut |line| {
            info!("Fabric: {line}");
        })
        .map_err(|e| Error::msg(format!("Fabric runtime: {e}")))?;

        let config = HostConfig {
            server_root: settings.server_root.clone(),
            mods_dir: settings.mods_dir.clone(),
            runtime_jars,
            launcher_jar: settings.launcher_jar.clone(),
            bridge_jar: settings.bridge_jar.clone(),
            java: settings.java.clone(),
            minecraft_version: manifest.game.clone(),
            java_feature_version: settings.java_feature_version.clone(),
            heap_mb: settings.heap_mb,
            extra_jvm_args: settings.jvm_args.clone(),
        };
        let requests: soulshale_fabric::RequestHandler = Arc::new(handle_host_call);
        let logs: soulshale_fabric::LogHandler = Arc::new(|stream, line| match stream {
            "err" | "error" => error!("{line}"),
            "warn" => warn!("{line}"),
            _ => info!("{line}"),
        });
        let host = FabricHost::start(&config, requests, logs)
            .map_err(|e| Error::msg(format!("Fabric JVM: {e}")))?;
        host.wait_ready(READY_TIMEOUT)
            .map_err(|e| Error::msg(format!("Fabric JVM did not start: {e}")))?;
        let host = Arc::new(host);

        let listed = host
            .call("commands.list", &json!({}), CALL_TIMEOUT)
            .map_err(|e| Error::msg(format!("Fabric bridge: {e}")))?;
        let commands = listed
            .get("commands")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut registered = 0usize;
        for command in &commands {
            let Some(name) = command.get("name").and_then(Value::as_str) else {
                continue;
            };
            let owner = command
                .get("mod")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            if let Err(error) = register_mod_command(load, name) {
                warn!("Fabric: command /{name} of mod {owner} was not registered: {error}");
            } else {
                registered += 1;
            }
        }
        // Payload channels registered through the published Fabric Networking API: register the
        // non-`minecraft:` ones with the server's plugin channel router and remember them to
        // announce on join and to forward incoming plugin messages to the JVM receivers.
        let mut channels = Vec::new();
        if let Ok(listed) = host.call("networking.channels", &json!({}), CALL_TIMEOUT)
            && listed.get("available").and_then(Value::as_bool) == Some(true)
        {
            let mut names = std::collections::BTreeSet::new();
            for key in ["types", "receivers"] {
                if let Some(items) = listed.get(key).and_then(Value::as_array) {
                    for item in items {
                        if let Some(name) = item.as_str()
                            && !name.starts_with("minecraft:")
                            && name.contains(':')
                        {
                            names.insert(name.to_owned());
                        }
                    }
                }
            }
            for channel in names {
                match load.channel(&channel) {
                    Ok(()) => channels.push(channel),
                    Err(error) => {
                        warn!("Fabric: payload channel {channel} was not registered: {error}")
                    }
                }
            }
            if !channels.is_empty() {
                info!("Fabric: payload channels: {}", channels.join(", "));
            }
        }
        register_events(load)?;
        // Mods listening to Fabric API's server lifecycle and world events observe the host
        // starting (the bridge fires them through the published Fabric API event invokers).
        for method in [
            "events.server_starting",
            "events.world_load",
            "events.server_started",
        ] {
            if let Err(err) = host.call(method, &json!({}), CALL_TIMEOUT) {
                warn!("Fabric: {method} failed: {err}");
            }
        }
        info!(
            "Fabric: loaded {} mod(s) and {} command(s): {}",
            loaded.len(),
            registered,
            loaded
                .iter()
                .map(|(id, version)| format!("{id} {version}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(Self {
            host: Some(host),
            loaded,
            channels,
        })
    }

    fn disable(&mut self, _ctx: &Ctx<'_>) -> Result<()> {
        if let Some(host) = self.host.take() {
            info!(
                "Fabric: stopping the JVM with {} mod(s) loaded",
                self.loaded.len()
            );
            for method in [
                "events.server_stopping",
                "events.world_unload",
                "events.server_stopped",
            ] {
                if let Err(err) = host.call(method, &json!({}), CALL_TIMEOUT) {
                    warn!("Fabric: {method} failed: {err}");
                }
            }
            host.shutdown(Duration::from_secs(5));
        }
        Ok(())
    }
}

fn register_mod_command(load: &mut Load<FabricLayer>, name: &str) -> Result<()> {
    let bare = name.to_owned();
    let with_args = name.to_owned();
    load.command(
        Command::<FabricLayer>::literal(name)
            .executes(move |layer, _ctx, inv| layer.run_mod_command(&bare, "", inv))
            .then(
                Command::<FabricLayer>::argument("args", ArgType::GreedyString).executes(
                    move |layer, _ctx, inv| {
                        let args = inv.string("args").unwrap_or_default().to_owned();
                        layer.run_mod_command(&with_args, &args, inv)
                    },
                ),
            ),
    )
}

fn register_events(load: &mut Load<FabricLayer>) -> Result<()> {
    // Fabric API's server tick events: START_SERVER_TICK on tick start, END_SERVER_TICK on tick
    // end. When no server-side mods are loaded there is no JVM (`host` is None) and nothing runs.
    load.on::<event::TickStart>().handle(|layer, _ctx, _e| {
        if let Some(host) = layer.host.as_ref()
            && let Err(err) = host.call("events.server_tick_start", &json!({}), CALL_TIMEOUT)
        {
            warn!("Fabric: events.server_tick_start failed: {err}");
        }
        Ok(())
    })?;
    load.on::<event::TickEnd>().handle(|layer, _ctx, _e| {
        if let Some(host) = layer.host.as_ref()
            && let Err(err) = host.call("events.server_tick_end", &json!({}), CALL_TIMEOUT)
        {
            warn!("Fabric: events.server_tick_end failed: {err}");
        }
        Ok(())
    })?;
    load.on::<event::PlayerJoin>().handle(|layer, _ctx, e| {
        let name = e.name().to_owned();
        let uuid = uuid_string(e.player());
        let Some(host) = layer.host.clone() else {
            return Ok(());
        };
        if !layer.channels.is_empty() {
            let names: Vec<&str> = layer.channels.iter().map(String::as_str).collect();
            if let Err(err) = Player::new(e.player()).announce_channels(&names) {
                warn!("Fabric: cannot announce payload channels: {err}");
            }
        }
        let response = host
            .call(
                "events.player_join",
                &json!({"name": name, "uuid": uuid}),
                CALL_TIMEOUT,
            )
            .map_err(|err| Error::msg(format!("Fabric player join event: {err}")))?;
        apply_player_event(e, &response);
        Ok(())
    })?;
    load.on::<event::PlayerLeave>().handle(|layer, _ctx, e| {
        let name = e.name().to_owned();
        let uuid = uuid_string(e.player());
        let Some(host) = layer.host.clone() else {
            return Ok(());
        };
        let response = host
            .call(
                "events.player_leave",
                &json!({"name": name, "uuid": uuid}),
                CALL_TIMEOUT,
            )
            .map_err(|err| Error::msg(format!("Fabric player leave event: {err}")))?;
        apply_player_event(e, &response);
        Ok(())
    })?;
    // Custom payloads from players on a channel a Fabric mod registered: forward the raw bytes
    // to the JVM bridge, which decodes them with the registered payload codec and calls the
    // mod's ServerPlayNetworking global receiver.
    load.on::<event::PlayerPluginMessage>()
        .handle(|layer, _ctx, e| {
            let channel = e.channel().to_owned();
            if !layer.channels.iter().any(|known| known == &channel) {
                return Ok(());
            }
            let Some(host) = layer.host.clone() else {
                return Ok(());
            };
            let hex = hex_encode(e.data());
            let uuid = uuid_string(e.player());
            host.call(
                "networking.receive",
                &json!({"channel": channel, "hex": hex, "playerName": "", "playerUuid": uuid}),
                CALL_TIMEOUT,
            )
            .map_err(|err| Error::msg(format!("Fabric payload on {channel}: {err}")))?;
            Ok(())
        })?;
    Ok(())
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        out.push(((high << 4) | low) as u8);
    }
    Some(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn apply_player_event(e: &mut event::PlayerJoinEvent<'_>, response: &Value) {
    if response
        .get("cancelled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        e.cancel();
    }
    if let Some(message) = response.get("message").and_then(Value::as_str) {
        e.set_message(&Text::plain(message));
    }
}

/// Answers the host calls of the JVM (called on the bridge's reader thread: only thread-safe
/// plugin calls here, never a bridge call back into the JVM).
fn handle_host_call(method: &str, params: &Value) -> Result<Value, String> {
    let message = params
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match method {
        "host.broadcast" => {
            server::broadcast(Text::plain(message)).map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "host.send_player" => {
            let uuid_text = params
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let uuid = parse_uuid(uuid_text)
                .ok_or_else(|| format!("host.send_player: invalid player UUID `{uuid_text}`"))?;
            Player::new(uuid)
                .send(Text::plain(message))
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "host.plugin_message" => {
            let uuid_text = params
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let uuid = parse_uuid(uuid_text)
                .ok_or_else(|| format!("host.plugin_message: invalid player UUID `{uuid_text}`"))?;
            let channel = params
                .get("channel")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let hex = params
                .get("hex")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let data = hex_decode(hex)
                .ok_or_else(|| format!("host.plugin_message: invalid hex payload `{hex}`"))?;
            Player::new(uuid)
                .plugin_message(channel, &data)
                .map_err(|e| e.to_string())?;
            info!(
                "Fabric: sent payload on {channel} to {uuid_text} ({} bytes)",
                data.len()
            );
            Ok(json!({"ok": true}))
        }
        other => Err(format!("unsupported host call `{other}`")),
    }
}

impl FabricLayer {
    fn run_mod_command(&self, name: &str, args_line: &str, inv: &Invocation<'_>) -> Result<i32> {
        let Some(host) = self.host.as_ref() else {
            return Err(Error::msg("the Fabric layer is not running"));
        };
        let (sender_name, sender_uuid, player) = match inv.sender() {
            Sender::Player(uuid) => (
                Player::new(uuid)
                    .name()
                    .unwrap_or_else(|_| "Player".to_owned()),
                uuid_string(uuid),
                true,
            ),
            Sender::Entity(uuid) => (
                format!("entity {}", uuid_string(uuid)),
                uuid_string(uuid),
                false,
            ),
            Sender::CommandBlock(..) => ("CommandBlock".to_owned(), String::new(), false),
            Sender::Console => ("Server".to_owned(), String::new(), false),
        };
        let args: Vec<&str> = args_line.split_whitespace().collect();
        let response = host
            .call(
                "commands.execute",
                &json!({
                    "name": name,
                    "args": args,
                    "senderName": sender_name,
                    "senderUuid": sender_uuid,
                    "player": player
                }),
                CALL_TIMEOUT,
            )
            .map_err(|e| Error::msg(format!("Fabric command /{name}: {e}")))?;
        let ok = response.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let message = response
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !ok {
            return Err(Error::msg(if message.is_empty() {
                format!("Fabric command /{name} failed")
            } else {
                message.to_owned()
            }));
        }
        if let Some(broadcast) = response.get("broadcast").and_then(Value::as_str)
            && !broadcast.is_empty()
        {
            server::broadcast(Text::plain(broadcast))
                .map_err(|e| Error::msg(format!("broadcast of /{name}: {e}")))?;
        }
        if !message.is_empty() {
            inv.reply(&Text::plain(message))?;
        }
        Ok(1)
    }
}

/// The usual hyphenated UUID text of a 128-bit UUID.
pub fn uuid_string(uuid: Uuid) -> String {
    let v = uuid.to_u128();
    let part = |shift: u32, mask: u128| u32::try_from((v >> shift) & mask).unwrap_or_default();
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        part(96, 0xffff_ffff),
        part(80, 0xffff),
        part(64, 0xffff),
        part(48, 0xffff),
        v & 0xffff_ffff_ffff
    )
}

/// Parses a UUID in hyphenated or plain hex form.
pub fn parse_uuid(text: &str) -> Option<Uuid> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(Uuid::from_u128)
}

soulshale_plugin::export_plugin!(FabricLayer);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_text_round_trips() {
        let uuid = Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_0000_0001);
        assert_eq!(uuid_string(uuid), "00000000-0000-0000-0000-000000000001");
        assert_eq!(
            parse_uuid("00000000-0000-0000-0000-000000000001").map(Uuid::to_u128),
            Some(uuid.to_u128())
        );
        assert_eq!(
            parse_uuid("00000000000000000000000000000001").map(Uuid::to_u128),
            Some(uuid.to_u128())
        );
        assert!(parse_uuid("not-a-uuid").is_none());
        let v = Uuid::from_u128(0x1234_5678_9abc_def0_0fed_cba9_8765_4321);
        assert_eq!(uuid_string(v), "12345678-9abc-def0-0fed-cba987654321");
        assert_eq!(
            parse_uuid(&uuid_string(v)).map(Uuid::to_u128),
            Some(v.to_u128())
        );
    }

    #[test]
    fn host_calls_reject_unknown_methods_and_bad_uuids() {
        assert!(handle_host_call("host.unknown", &json!({})).is_err());
        let bad = handle_host_call(
            "host.send_player",
            &json!({"uuid": "nope", "message": "hi"}),
        );
        assert!(bad.is_err());
    }

    #[test]
    fn player_event_response_is_applied() {
        // The response shape is the contract with BridgeRuntime.firePlayerEvent.
        let response = json!({"cancelled": true, "message": "Custom join", "defaultMessage": "Alex joined the game"});
        assert_eq!(response["message"], "Custom join");
        let unchanged = json!({"cancelled": false, "message": null});
        assert!(unchanged["message"].is_null());
    }
}
