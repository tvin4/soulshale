//! The Soulshale NeoForge layer plugin (`plugins/neoforge/`).
//!
//! On `load` it resolves the NeoForge jars in `mods/` (`META-INF/neoforge.mods.toml`) and runs
//! one of two backends:
//! - `host` (default): downloads the pinned NeoForge annotation/event-bus runtime, starts the
//!   sidecar `NeoForgeHost` JVM (real FML discovery, real `EventBus`) and exposes the loaded
//!   `@Mod` classes through `/neoforge`. `/neoforge post <eventClass> <arg>` posts an event on
//!   the real NeoForge `EventBus`. There are no transformed Minecraft classes in this mode.
//! - `official` (`SOULSHALE_NEOFORGE_MODE=official`): downloads the SHA-256-pinned official
//!   NeoForge 21.1.268 installer, installs the patched Minecraft 1.21.1 server into a cache
//!   folder and launches it with genuine ModLauncher/FML and the NeoForge jars from `mods/`.
//!   Unmodified published mods run in that official server process (verified with Create
//!   6.0.10 on 1.21.1). By default players who connect to this server get a vanilla
//!   configuration-phase transfer packet to the official server (`SOULSHALE_NEOFORGE_TRANSFER_HOST`,
//!   default `127.0.0.1`, port `SOULSHALE_NEOFORGE_PORT`) before the vanilla brand/feature
//!   packets, so even NeoForge clients (which reject non-NeoForge servers during configuration)
//!   reach it; `SOULSHALE_NEOFORGE_TRANSFER=off` disables that gateway. Starting Soulshale
//!   with `SOULSHALE_FORWARD_TO=127.0.0.1:<port>` instead makes Soulshale's own port a raw
//!   TCP forwarder to the official backend (no client transfer or second public port). The
//!   companion mod `soulshale_bridge` exports the backend's registry snapshot and world block
//!   snapshots, exposed through `/neoforge registry`, `/neoforge find`, `/neoforge cmd` and
//!   `/neoforge world`. The official server is still a separate process/world, not Soulshale's
//!   Rust world.
//!
//! Without NeoForge mods in `mods/` no JVM is started.

#![forbid(unsafe_code)]
#![allow(
    clippy::doc_markdown,
    reason = "product names such as NeoForge and FML are written as they are"
)]

mod host;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_neoforge::bridge::{self, RegistrySnapshot, WorldSnapshot};
use soulshale_neoforge::build::{build_host, build_official_bridge_jar};
use soulshale_neoforge::official::{
    LogSink, OfficialServer, OfficialServerConfig, configure_properties, ensure_installer_in,
    install_server_in, mods_dir as official_mods_dir, write_eula,
};
use soulshale_neoforge::resolve::{NeoForgeResolution, discover_in, resolve_in};
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};
use soulshale_platform::fs;
use soulshale_plugin::abi::network::packet_state;
use soulshale_plugin::nbt::{Compound, Nbt};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{BlockState, Invocation, error, info, network, raw, warn};

use host::{HostConfig, NeoForgeHostProcess};
use settings::{Mode, Settings};

const READY_TIMEOUT: Duration = Duration::from_secs(120);
const OFFICIAL_READY_TIMEOUT: Duration = Duration::from_secs(240);
const STOP_TIMEOUT: Duration = Duration::from_secs(30);
const HEAP_MB: u32 = 256;
/// Where `/neoforge native place`/`get` exercise the native Rust world.
const NATIVE_X: i32 = 5;
const NATIVE_Y: i32 = 100;
const NATIVE_Z: i32 = 7;

enum Backend {
    Host(NeoForgeHostProcess),
    Official { server: OfficialServer, port: u16 },
}

/// The NeoForge layer plugin state.
pub struct NeoForgeLayer {
    backend: Option<Backend>,
    mode: Mode,
    mods: Vec<String>,
    /// Registry snapshot exported by the official backend's companion bridge mod.
    registry: Option<RegistrySnapshot>,
    /// The official install directory (for the bridge's world snapshot).
    official_dir: Option<PathBuf>,
}

/// Whether the server folder's `eula.txt` accepts the Minecraft EULA.
fn eula_accepted(server_root: &Path) -> bool {
    let Ok(text) = fs::read_to_string(server_root.join("eula.txt")) else {
        return false;
    };
    text.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim() == "eula" && value.trim().eq_ignore_ascii_case("true")
        })
    })
}

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Host => "NeoForge prototype",
        Mode::Official => "NeoForge official",
    }
}

impl Plugin for NeoForgeLayer {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        let settings = Settings::from_env().map_err(Error::msg)?;
        let manifest_path = settings.server_root.join("dynamic-registry.json");
        if settings.mode == Mode::Host {
            // The manifest is generated cache from an official-mode run; host mode has none.
            let _ = fs::remove_file(&manifest_path);
        }
        let resolution = match settings.mode {
            Mode::Host => match resolve_in(&settings.mods_dir) {
                Ok(resolution) => resolution,
                Err(errors) => {
                    for error in &errors {
                        error!("NeoForge: {error}");
                    }
                    return Err(Error::msg(format!(
                        "NeoForge mods in {} could not be resolved ({} problem(s)): {}",
                        settings.mods_dir.display(),
                        errors.len(),
                        errors.join("; ")
                    )));
                }
            },
            Mode::Official => match discover_in(&settings.mods_dir) {
                Ok(resolution) => resolution,
                Err(errors) => {
                    for error in &errors {
                        error!("NeoForge: {error}");
                    }
                    return Err(Error::msg(format!(
                        "NeoForge mods in {} could not be read ({} problem(s)): {}",
                        settings.mods_dir.display(),
                        errors.len(),
                        errors.join("; ")
                    )));
                }
            },
        };
        for skipped in &resolution.skipped {
            info!("NeoForge: {skipped}");
        }
        if resolution.mods.is_empty() {
            let _ = fs::remove_file(&manifest_path);
            let _ = fs::remove_file(settings.server_root.join("mod-packs.json"));
            info!(
                "NeoForge: no NeoForge mods in {}; the {} backend is not started",
                settings.mods_dir.display(),
                settings.mode.as_str()
            );
            return Ok(Self {
                backend: None,
                mode: settings.mode,
                mods: Vec::new(),
                registry: None,
                official_dir: None,
            });
        }
        let mods: Vec<String> = resolution
            .mods
            .iter()
            .map(|m| format!("{} {} ({})", m.mod_id, m.version, m.display_name))
            .collect();
        let (backend, registry) = match settings.mode {
            Mode::Host => (start_host(&settings, &resolution)?, None),
            Mode::Official => {
                let (backend, registry) = start_official(&settings, &resolution, &mods)?;
                (backend, Some(registry))
            }
        };
        let official_dir = (settings.mode == Mode::Official).then(|| settings.official_dir.clone());
        if let Err(e) = write_mod_packs_manifest(&settings) {
            warn!("NeoForge: mod jar data manifest: {e}");
        }
        if let Some(snapshot) = &registry {
            info!(
                "NeoForge official: bridge registry snapshot {}",
                snapshot.summary()
            );
        }
        // In official mode players who join this server are handed over to the real NeoForge
        // server with a vanilla transfer packet (a client reconnects to the official server,
        // which has the real patched Minecraft/NeoForge classes and the mods from `mods/`).
        if let (Mode::Official, Backend::Official { port, .. }) = (settings.mode, &backend)
            && settings.transfer
        {
            let port = *port;
            let host = settings.transfer_host.clone();
            let target = format!("{host}:{port}");
            let handler_target = target.clone();
            // Configuration-phase transfer: the client gets `transfer` before the first
            // `update_enabled_features`, so even a NeoForge client that refuses vanilla servers
            // (and would reject Soulshale's non-NeoForge handshake) is sent to the official
            // NeoForge server before it can disconnect. The play-state PlayerJoin transfer below
            // remains as a fallback for connections that somehow reach the world.
            let transfer_value = Compound::new()
                .with("host", Nbt::String(host.clone()))
                .with("port", Nbt::Int(i32::from(port)));
            let transfer_body = network::encode(
                packet_state::CONFIGURATION,
                true,
                "minecraft:transfer",
                &transfer_value,
            )
            .map_err(|e| Error::msg(format!("NeoForge gateway transfer packet: {e}")))?;
            let features_id = network::packet_id(
                packet_state::CONFIGURATION,
                true,
                "minecraft:update_enabled_features",
            )
            .map_err(|e| Error::msg(format!("NeoForge gateway update_enabled_features: {e}")))?;
            let payload_id = network::packet_id(
                packet_state::CONFIGURATION,
                true,
                "minecraft:custom_payload",
            )
            .map_err(|e| Error::msg(format!("NeoForge gateway custom_payload: {e}")))?;
            // `start_configuration` sends the `minecraft:brand` custom payload first. A NeoForge
            // client treats a server brand before any NeoForge negotiation as a vanilla server
            // and disconnects immediately, so the first configuration custom payload is replaced
            // by the transfer. `update_enabled_features` (the next packet) is cancelled too so
            // no client ever sees the vanilla configuration.
            network::listen(true, packet_state::CONFIGURATION, payload_id).handle(
                move |packet| {
                    let connection = packet.connection();
                    raw::network::hold_configuration(connection)?;
                    raw::network::send_connection(connection, &transfer_body, 0)?;
                    packet.cancel();
                    Ok(())
                },
            )?;
            network::listen(true, packet_state::CONFIGURATION, features_id).handle(|packet| {
                packet.cancel();
                Ok(())
            })?;
            info!(
                "NeoForge official: configuration-phase transfer to the official NeoForge server at {target} is active"
            );
            load.on::<event::PlayerJoin>()
                .handle(move |_layer, _ctx, e| {
                    let player = Player::new(e.player());
                    match player.transfer(&host, u32::from(port)) {
                        Ok(()) => {
                            info!(
                                "NeoForge official: transferred {} to {handler_target}",
                                e.name()
                            );
                        }
                        Err(err) => {
                            warn!(
                                "NeoForge official: cannot transfer {} to {handler_target}: {err}",
                                e.name()
                            );
                        }
                    }
                    Ok(())
                })?;
            info!(
                "NeoForge official: players joining this server are transferred to the official NeoForge server at {target} (set SOULSHALE_NEOFORGE_TRANSFER=off to disable)"
            );
        } else if settings.mode == Mode::Host && settings.transfer {
            warn!(
                "SOULSHALE_NEOFORGE_TRANSFER is only used in official mode; players are not transferred in host mode"
            );
        }
        info!(
            "{}: loaded {} mod(s): {}",
            mode_label(settings.mode),
            mods.len(),
            mods.join(", ")
        );
        load.command(
            Command::<NeoForgeLayer>::literal("neoforge")
                .executes(|layer, _ctx, inv| {
                    inv.reply(&Text::plain(layer.list_text()))?;
                    Ok(1)
                })
                .then(Command::<NeoForgeLayer>::literal("post").then(
                    Command::<NeoForgeLayer>::argument("args", ArgType::GreedyString).executes(
                        |layer, _ctx, inv| {
                            let args = inv.string("args").unwrap_or_default().to_owned();
                            layer.post_command(&args, inv)
                        },
                    ),
                ))
                .then(
                    Command::<NeoForgeLayer>::literal("registry")
                        .executes(|layer, _ctx, inv| layer.registry_command(None, inv))
                        .then(
                            Command::<NeoForgeLayer>::argument("namespace", ArgType::GreedyString)
                                .executes(|layer, _ctx, inv| {
                                    let ns = inv.string("namespace").unwrap_or_default().to_owned();
                                    let ns = ns.trim();
                                    layer.registry_command((!ns.is_empty()).then_some(ns), inv)
                                }),
                        ),
                )
                .then(Command::<NeoForgeLayer>::literal("find").then(
                    Command::<NeoForgeLayer>::argument("name", ArgType::GreedyString).executes(
                        |layer, _ctx, inv| {
                            let name = inv.string("name").unwrap_or_default().to_owned();
                            layer.find_command(name.trim(), inv)
                        },
                    ),
                ))
                .then(Command::<NeoForgeLayer>::literal("cmd").then(
                    Command::<NeoForgeLayer>::argument("line", ArgType::GreedyString).executes(
                        |layer, _ctx, inv| {
                            let line = inv.string("line").unwrap_or_default().to_owned();
                            layer.cmd_command(&line, inv)
                        },
                    ),
                ))
                .then(
                    Command::<NeoForgeLayer>::literal("world")
                        .executes(|layer, _ctx, inv| layer.world_command(inv)),
                )
                .then(
                    Command::<NeoForgeLayer>::literal("native")
                        .then(
                            Command::<NeoForgeLayer>::literal("place")
                                .then(
                                    Command::<NeoForgeLayer>::argument(
                                        "block",
                                        ArgType::GreedyString,
                                    )
                                    .executes(
                                        |layer, _ctx, inv| {
                                            let block =
                                                inv.string("block").unwrap_or_default().to_owned();
                                            layer.native_place_command(&block, inv)
                                        },
                                    ),
                                )
                                .then(
                                    Command::<NeoForgeLayer>::literal("at").then(
                                        Command::<NeoForgeLayer>::argument(
                                            "x",
                                            ArgType::Integer {
                                                min: None,
                                                max: None,
                                            },
                                        )
                                        .then(
                                            Command::<NeoForgeLayer>::argument(
                                                "y",
                                                ArgType::Integer {
                                                    min: None,
                                                    max: None,
                                                },
                                            )
                                            .then(
                                                Command::<NeoForgeLayer>::argument(
                                                    "z",
                                                    ArgType::Integer {
                                                        min: None,
                                                        max: None,
                                                    },
                                                )
                                                .then(
                                                    Command::<NeoForgeLayer>::argument(
                                                        "block",
                                                        ArgType::GreedyString,
                                                    )
                                                    .executes(|layer, _ctx, inv| {
                                                        let x = i32::try_from(
                                                            inv.int("x").unwrap_or(0),
                                                        )
                                                        .unwrap_or(0);
                                                        let y = i32::try_from(
                                                            inv.int("y").unwrap_or(0),
                                                        )
                                                        .unwrap_or(0);
                                                        let z = i32::try_from(
                                                            inv.int("z").unwrap_or(0),
                                                        )
                                                        .unwrap_or(0);
                                                        let block = inv
                                                            .string("block")
                                                            .unwrap_or_default()
                                                            .to_owned();
                                                        layer.native_place_at_command(
                                                            x, y, z, &block, inv,
                                                        )
                                                    }),
                                                ),
                                            ),
                                        ),
                                    ),
                                ),
                        )
                        .then(
                            Command::<NeoForgeLayer>::literal("get")
                                .executes(|layer, _ctx, inv| layer.native_get_command(inv))
                                .then(
                                    Command::<NeoForgeLayer>::literal("at").then(
                                        Command::<NeoForgeLayer>::argument(
                                            "x",
                                            ArgType::Integer {
                                                min: None,
                                                max: None,
                                            },
                                        )
                                        .then(
                                            Command::<NeoForgeLayer>::argument(
                                                "y",
                                                ArgType::Integer {
                                                    min: None,
                                                    max: None,
                                                },
                                            )
                                            .then(
                                                Command::<NeoForgeLayer>::argument(
                                                    "z",
                                                    ArgType::Integer {
                                                        min: None,
                                                        max: None,
                                                    },
                                                )
                                                .executes(|layer, _ctx, inv| {
                                                    let x =
                                                        i32::try_from(inv.int("x").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    let y =
                                                        i32::try_from(inv.int("y").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    let z =
                                                        i32::try_from(inv.int("z").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    layer.native_get_at_command(x, y, z, inv)
                                                }),
                                            ),
                                        ),
                                    ),
                                ),
                        )
                        .then(
                            Command::<NeoForgeLayer>::literal("item").then(
                                Command::<NeoForgeLayer>::argument("item", ArgType::GreedyString)
                                    .executes(|layer, _ctx, inv| {
                                        let item =
                                            inv.string("item").unwrap_or_default().to_owned();
                                        layer.native_item_command(&item, inv)
                                    }),
                            ),
                        )
                        .then(
                            Command::<NeoForgeLayer>::literal("be")
                                .executes(|layer, _ctx, inv| layer.native_be_get_command(inv))
                                .then(
                                    Command::<NeoForgeLayer>::literal("at").then(
                                        Command::<NeoForgeLayer>::argument(
                                            "x",
                                            ArgType::Integer {
                                                min: None,
                                                max: None,
                                            },
                                        )
                                        .then(
                                            Command::<NeoForgeLayer>::argument(
                                                "y",
                                                ArgType::Integer {
                                                    min: None,
                                                    max: None,
                                                },
                                            )
                                            .then(
                                                Command::<NeoForgeLayer>::argument(
                                                    "z",
                                                    ArgType::Integer {
                                                        min: None,
                                                        max: None,
                                                    },
                                                )
                                                .executes(|layer, _ctx, inv| {
                                                    let x =
                                                        i32::try_from(inv.int("x").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    let y =
                                                        i32::try_from(inv.int("y").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    let z =
                                                        i32::try_from(inv.int("z").unwrap_or(0))
                                                            .unwrap_or(0);
                                                    layer.native_be_at_command(x, y, z, inv)
                                                }),
                                            ),
                                        ),
                                    ),
                                )
                                .then(
                                    Command::<NeoForgeLayer>::literal("merge")
                                        .then(
                                            Command::<NeoForgeLayer>::argument(
                                                "snbt",
                                                ArgType::GreedyString,
                                            )
                                            .executes(
                                                |layer, _ctx, inv| {
                                                    let snbt = inv
                                                        .string("snbt")
                                                        .unwrap_or_default()
                                                        .to_owned();
                                                    layer.native_be_merge_command(&snbt, inv)
                                                },
                                            ),
                                        )
                                        .then(
                                            Command::<NeoForgeLayer>::literal("at").then(
                                                Command::<NeoForgeLayer>::argument(
                                                    "x",
                                                    ArgType::Integer {
                                                        min: None,
                                                        max: None,
                                                    },
                                                )
                                                .then(
                                                    Command::<NeoForgeLayer>::argument(
                                                        "y",
                                                        ArgType::Integer {
                                                            min: None,
                                                            max: None,
                                                        },
                                                    )
                                                    .then(
                                                        Command::<NeoForgeLayer>::argument(
                                                            "z",
                                                            ArgType::Integer {
                                                                min: None,
                                                                max: None,
                                                            },
                                                        )
                                                        .then(
                                                            Command::<NeoForgeLayer>::argument(
                                                                "snbt",
                                                                ArgType::GreedyString,
                                                            )
                                                            .executes(|layer, _ctx, inv| {
                                                                let x = i32::try_from(
                                                                    inv.int("x").unwrap_or(0),
                                                                )
                                                                .unwrap_or(0);
                                                                let y = i32::try_from(
                                                                    inv.int("y").unwrap_or(0),
                                                                )
                                                                .unwrap_or(0);
                                                                let z = i32::try_from(
                                                                    inv.int("z").unwrap_or(0),
                                                                )
                                                                .unwrap_or(0);
                                                                let snbt = inv
                                                                    .string("snbt")
                                                                    .unwrap_or_default()
                                                                    .to_owned();
                                                                layer.native_be_merge_at_command(
                                                                    x, y, z, &snbt, inv,
                                                                )
                                                            }),
                                                        ),
                                                    ),
                                                ),
                                            ),
                                        ),
                                ),
                        ),
                ),
        )?;
        Ok(Self {
            backend: Some(backend),
            mode: settings.mode,
            mods,
            registry,
            official_dir,
        })
    }

    fn disable(&mut self, _ctx: &Ctx<'_>) -> Result<()> {
        match self.backend.take() {
            Some(Backend::Host(host)) => {
                info!(
                    "NeoForge: stopping the JVM with {} mod(s) loaded",
                    self.mods.len()
                );
                if let Err(e) = host.shutdown(Duration::from_secs(5)) {
                    warn!("NeoForge: {e}");
                }
            }
            Some(Backend::Official { mut server, .. }) => {
                info!(
                    "NeoForge: stopping the official server with {} mod(s) loaded",
                    self.mods.len()
                );
                if let Err(e) = server.stop(STOP_TIMEOUT) {
                    warn!("NeoForge: {e}");
                }
            }
            None => {}
        }
        Ok(())
    }
}

/// Starts the lightweight sidecar host (real FML discovery and `EventBus`, no Minecraft
/// classes).
fn start_host(settings: &Settings, resolution: &NeoForgeResolution) -> Result<Backend> {
    let manifest = manifest().map_err(Error::msg)?;
    let runtime_jars = ensure_runtime_in(&settings.runtime_dir, &manifest, &mut |line| {
        info!("NeoForge: {line}");
    })
    .map_err(|e| Error::msg(format!("NeoForge runtime: {e}")))?;
    let host_jar = if settings.host_jar.is_file() {
        settings.host_jar.clone()
    } else {
        let cache = settings.mods_dir.join(".cache").join("neoforge");
        build_host(&cache, &runtime_jars)
            .map_err(|e| Error::msg(format!("NeoForge host jar: {e}")))?
    };
    let logs = Arc::new(|line: &str| info!("NeoForge JVM: {line}"));
    let config = HostConfig {
        java: settings.java.clone(),
        server_root: settings.server_root.clone(),
        mods_dir: settings.mods_dir.clone(),
        runtime_jars,
        host_jar,
        mod_args: resolution.host_args(),
        heap_mb: HEAP_MB,
        logs,
    };
    Ok(Backend::Host(
        NeoForgeHostProcess::start(&config, READY_TIMEOUT)
            .map_err(|e| Error::msg(format!("NeoForge JVM: {e}")))?,
    ))
}

/// Copies `jars` into the official install's `mods/` folder, removing stale cached jars.
fn sync_official_mods(official_mods: &Path, jars: &[PathBuf]) -> Result<(), String> {
    fs::create_dir_all(official_mods).map_err(|e| format!("{}: {e}", official_mods.display()))?;
    let mut wanted = std::collections::HashSet::new();
    for jar in jars {
        let name = jar
            .file_name()
            .ok_or_else(|| format!("{} has no file name", jar.display()))?
            .to_string_lossy()
            .into_owned();
        wanted.insert(name);
    }
    let entries =
        fs::read_dir(official_mods).map_err(|e| format!("{}: {e}", official_mods.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", official_mods.display()))?;
        let path = entry.path();
        let is_jar = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"));
        if is_jar {
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            if !wanted.contains(&name) {
                fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    for jar in jars {
        let name = jar
            .file_name()
            .ok_or_else(|| format!("{} has no file name", jar.display()))?;
        let dest = official_mods.join(name);
        fs::copy(jar, &dest)
            .map_err(|e| format!("{} -> {}: {e}", jar.display(), dest.display()))?;
    }
    Ok(())
}

/// Writes the non-Vanilla names of the bridge registry snapshot to `<server>/dynamic-registry.json`;
/// the server builder registers them into Soulshale's dynamic block/item registry after plugin
/// load, before chunk facts/worlds exist.
/// Recursively collects NeoForge universal jars (they carry the common `c:` data pack tags)
/// under `dir` down to `depth` directory levels.
fn collect_universal_jars(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_universal_jars(&path, depth - 1, out);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("-universal.jar"))
            && !out.contains(&path)
        {
            out.push(path);
        }
    }
}

/// Writes `<server>/mod-packs.json`: extra jars whose data pack content the native server reads
/// together with the mod jars of `mods/` (NeoForge's universal jar defines the common `c:`
/// item tags that modded recipes use). The native server merges them in its mod data loader.
fn write_mod_packs_manifest(settings: &Settings) -> Result<(), String> {
    let mut jars: Vec<PathBuf> = Vec::new();
    collect_universal_jars(
        &settings
            .official_dir
            .join("libraries")
            .join("net")
            .join("neoforged")
            .join("neoforge"),
        3,
        &mut jars,
    );
    collect_universal_jars(&settings.runtime_dir, 3, &mut jars);
    jars.sort();
    let list: Vec<String> = jars
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let manifest = serde_json::json!({ "jars": list });
    let path = settings.server_root.join("mod-packs.json");
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_dynamic_registry_manifest(
    settings: &Settings,
    registry: &RegistrySnapshot,
) -> Result<(), String> {
    let modded = |names: &[String]| -> Vec<String> {
        names
            .iter()
            .filter(|name| !name.starts_with("minecraft:"))
            .cloned()
            .collect()
    };
    let blocks = modded(&registry.blocks);
    let items = modded(&registry.items);
    // State properties, their default values and block entity types of the modded blocks, so
    // the Rust registry gives them the same state space and a generic ticking block entity.
    let mut properties_json = serde_json::Map::new();
    for (name, properties) in &registry.block_properties {
        if !name.starts_with("minecraft:") {
            properties_json.insert(
                name.clone(),
                serde_json::to_value(properties).map_err(|e| e.to_string())?,
            );
        }
    }
    let mut defaults_json = serde_json::Map::new();
    for (name, defaults) in &registry.block_default_states {
        if !name.starts_with("minecraft:") {
            defaults_json.insert(
                name.clone(),
                serde_json::to_value(defaults).map_err(|e| e.to_string())?,
            );
        }
    }
    let mut block_entities_json = serde_json::Map::new();
    for (name, kind) in &registry.block_entities_of_blocks {
        if !name.starts_with("minecraft:") {
            block_entities_json.insert(name.clone(), serde_json::Value::String(kind.clone()));
        }
    }
    // Create's stress impact/capacity per block (exported by the bridge via reflection).
    let mut impacts_json = serde_json::Map::new();
    for (name, value) in &registry.block_stress_impacts {
        if !name.starts_with("minecraft:")
            && let Some(number) = serde_json::Number::from_f64(*value)
        {
            impacts_json.insert(name.clone(), serde_json::Value::Number(number));
        }
    }
    let mut capacities_json = serde_json::Map::new();
    for (name, value) in &registry.block_stress_capacities {
        if !name.starts_with("minecraft:")
            && let Some(number) = serde_json::Number::from_f64(*value)
        {
            capacities_json.insert(name.clone(), serde_json::Value::Number(number));
        }
    }
    // Official NeoForge client registry ids (state/item/block entity/menu) for remapping the
    // ids of dynamic entries in packets sent to matching modded clients.
    let mut official_states_json = serde_json::Map::new();
    let string_map = |map: &std::collections::BTreeMap<String, String>| -> serde_json::Value {
        serde_json::Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), serde_json::Value::String(value.clone())))
                .collect(),
        )
    };
    for (name, info) in &registry.official_block_states {
        if name.starts_with("minecraft:") {
            continue;
        }
        let states: Vec<serde_json::Value> = info
            .states
            .iter()
            .map(|state| {
                serde_json::json!({
                    "id": state.id,
                    "properties": string_map(&state.properties),
                })
            })
            .collect();
        official_states_json.insert(
            name.clone(),
            serde_json::json!({
                "default": string_map(&info.default),
                "states": states,
            }),
        );
    }
    let id_map = |map: &std::collections::BTreeMap<String, u16>| -> serde_json::Value {
        serde_json::Value::Object(
            map.iter()
                .filter(|(name, _)| !name.starts_with("minecraft:"))
                .map(|(name, id)| (name.clone(), serde_json::Value::from(*id)))
                .collect(),
        )
    };
    let manifest = serde_json::json!({
        "blocks": blocks,
        "items": items,
        "block_properties": properties_json,
        "block_default_states": defaults_json,
        "block_entities_of_blocks": block_entities_json,
        "block_stress_impacts": impacts_json,
        "block_stress_capacities": capacities_json,
        "official_block_states": official_states_json,
        "official_item_ids": id_map(&registry.official_item_ids),
        "official_block_entity_type_ids": id_map(&registry.official_block_entity_type_ids),
        "official_menu_ids": id_map(&registry.official_menu_ids),
    });
    let path = settings.server_root.join("dynamic-registry.json");
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    info!(
        "NeoForge official: wrote dynamic registry manifest {} ({} block(s), {} item(s), {} block(s) with properties, {} with a block entity type)",
        path.display(),
        blocks.len(),
        items.len(),
        properties_json.len(),
        block_entities_json.len()
    );
    Ok(())
}

/// Starts the official NeoForge 21.1.268 server (patched Minecraft 1.21.1 + ModLauncher/FML)
/// with the discovered NeoForge mod jars.
fn start_official(
    settings: &Settings,
    resolution: &NeoForgeResolution,
    mods: &[String],
) -> Result<(Backend, RegistrySnapshot)> {
    if !eula_accepted(&settings.server_root) {
        return Err(Error::msg(format!(
            "the official NeoForge runtime requires accepting the Minecraft EULA in {} (eula.txt with eula=true)",
            settings.server_root.join("eula.txt").display()
        )));
    }
    let mut progress = |line: &str| info!("NeoForge: {line}");
    let installer = ensure_installer_in(&settings.installer_dir, &mut progress)
        .map_err(|e| Error::msg(format!("NeoForge installer: {e}")))?;
    install_server_in(
        &settings.official_dir,
        &installer,
        &settings.java,
        &mut progress,
    )
    .map_err(|e| Error::msg(format!("NeoForge installer: {e}")))?;
    let mut jars: Vec<PathBuf> = resolution.mods.iter().map(|m| m.jar.clone()).collect();
    jars.sort();
    jars.dedup();
    let official_mods = official_mods_dir(&settings.official_dir);
    sync_official_mods(&official_mods, &jars)
        .map_err(|e| Error::msg(format!("NeoForge official mods: {e}")))?;
    // Companion mod: exports the real registry names and world snapshots from this official
    // backend for Soulshale's plugin (`/neoforge registry`, `/neoforge find`, `/neoforge world`).
    let classpath = bridge::library_jars(&settings.official_dir)
        .map_err(|e| Error::msg(format!("NeoForge bridge libraries: {e}")))?;
    let bridge_jar =
        build_official_bridge_jar(&settings.official_dir.join(bridge::BRIDGE_DIR), &classpath)
            .map_err(|e| Error::msg(format!("NeoForge bridge mod: {e}")))?;
    fs::copy(&bridge_jar, official_mods.join(bridge::BRIDGE_JAR))
        .map_err(|e| {
            format!(
                "{} -> {}: {e}",
                bridge_jar.display(),
                official_mods.join(bridge::BRIDGE_JAR).display()
            )
        })
        .map_err(|e| Error::msg(format!("NeoForge bridge mod: {e}")))?;
    let _ = fs::remove_file(bridge::registry_path(&settings.official_dir));
    let _ = fs::remove_file(bridge::world_path(&settings.official_dir));
    write_eula(&settings.official_dir)
        .map_err(|e| Error::msg(format!("NeoForge official EULA: {e}")))?;
    configure_properties(&settings.official_dir, settings.official_port)
        .map_err(|e| Error::msg(format!("NeoForge official server.properties: {e}")))?;
    let logs: LogSink = Arc::new(|line: &str| info!("NeoForge server: {line}"));
    let config = OfficialServerConfig {
        java: settings.java.clone(),
        install_dir: settings.official_dir.clone(),
        heap_mb: settings.official_heap_mb,
        logs,
    };
    let mut server = OfficialServer::start(&config)
        .map_err(|e| Error::msg(format!("NeoForge official server: {e}")))?;
    let ready = server
        .wait_ready(OFFICIAL_READY_TIMEOUT)
        .map_err(|e| Error::msg(format!("NeoForge official server: {e}")))?;
    info!(
        "NeoForge official: real NeoForge 21.1.268 server ready on port {}: {} ({} mod(s): {})",
        settings.official_port,
        ready.trim(),
        mods.len(),
        mods.join(", ")
    );
    if soulshale_platform::env::var("SOULSHALE_FORWARD_TO").is_err() {
        info!(
            "NeoForge official: set SOULSHALE_FORWARD_TO=127.0.0.1:{} when starting Soulshale to forward raw connections on Soulshale's own port to the official server (no client transfer)",
            settings.official_port
        );
    }
    let registry_file = bridge::registry_path(&settings.official_dir);
    let deadline = Instant::now() + Duration::from_secs(10);
    let registry = loop {
        match RegistrySnapshot::load(&registry_file) {
            Ok(snapshot) => break snapshot,
            Err(e) if Instant::now() >= deadline => {
                warn!(
                    "NeoForge official: bridge registry snapshot {} was not written: {e}",
                    registry_file.display()
                );
                break RegistrySnapshot::default();
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    write_dynamic_registry_manifest(settings, &registry)
        .map_err(|e| Error::msg(format!("NeoForge dynamic registry manifest: {e}")))?;
    Ok((
        Backend::Official {
            server,
            port: settings.official_port,
        },
        registry,
    ))
}

impl NeoForgeLayer {
    fn list_text(&self) -> String {
        let label = mode_label(self.mode);
        if self.mods.is_empty() {
            format!("{label}: no mods loaded")
        } else if let Some(Backend::Official { port, .. }) = &self.backend {
            format!(
                "{label}: {} (real NeoForge 21.1.268 server on port {port})",
                self.mods.join(", ")
            )
        } else {
            format!("{label}: {}", self.mods.join(", "))
        }
    }

    fn post_command(&mut self, args_line: &str, inv: &Invocation<'_>) -> Result<i32> {
        let line = args_line.trim();
        let (event_class, arg) = line.split_once(' ').unwrap_or((line, ""));
        if event_class.is_empty() {
            return Err(Error::msg("usage: /neoforge post <eventClass> [arg]"));
        }
        let Some(backend) = self.backend.as_mut() else {
            return Err(Error::msg("the NeoForge layer has no running backend"));
        };
        let Backend::Host(host) = backend else {
            return Err(Error::msg(
                "the official NeoForge server runs its own event buses; /neoforge post is only available in host mode",
            ));
        };
        let value = host
            .post(event_class, arg)
            .map_err(|e| Error::msg(format!("NeoForge post {event_class}: {e}")))?;
        inv.reply(&Text::plain(format!("NeoForge event: {value}")))?;
        Ok(1)
    }

    fn registry_command(&self, namespace: Option<&str>, inv: &Invocation<'_>) -> Result<i32> {
        let Some(registry) = &self.registry else {
            return Err(Error::msg(
                "the NeoForge registry bridge is only available in official mode",
            ));
        };
        let text = match namespace {
            None => format!("NeoForge registry: {}", registry.summary()),
            Some(ns) => format!(
                "NeoForge registry `{ns}`: {}",
                registry.namespace_report(ns, 8)
            ),
        };
        inv.reply(&Text::plain(text))?;
        Ok(1)
    }

    fn find_command(&self, name: &str, inv: &Invocation<'_>) -> Result<i32> {
        let Some(registry) = &self.registry else {
            return Err(Error::msg(
                "the NeoForge registry bridge is only available in official mode",
            ));
        };
        if name.is_empty() {
            return Err(Error::msg("usage: /neoforge find <registry id>"));
        }
        let categories = registry.find(name);
        let text = if categories.is_empty() {
            format!("NeoForge registry: {name} is not registered")
        } else {
            format!("NeoForge registry: {name} is in {}", categories.join(", "))
        };
        inv.reply(&Text::plain(text))?;
        Ok(1)
    }

    fn cmd_command(&mut self, line: &str, inv: &Invocation<'_>) -> Result<i32> {
        let line = line.trim();
        if line.is_empty() {
            return Err(Error::msg("usage: /neoforge cmd <command line>"));
        }
        let Some(backend) = self.backend.as_mut() else {
            return Err(Error::msg("the NeoForge layer has no running backend"));
        };
        match backend {
            Backend::Official { server, .. } => {
                server
                    .command(line)
                    .map_err(|e| Error::msg(format!("NeoForge official command: {e}")))?;
                inv.reply(&Text::plain(format!("NeoForge official: sent `{line}`")))?;
                Ok(1)
            }
            Backend::Host(_) => Err(Error::msg(
                "/neoforge cmd is only available with the official server backend",
            )),
        }
    }

    fn world_command(&self, inv: &Invocation<'_>) -> Result<i32> {
        let Some(dir) = &self.official_dir else {
            return Err(Error::msg(
                "the NeoForge world bridge is only available in official mode",
            ));
        };
        let path = bridge::world_path(dir);
        let snapshot = WorldSnapshot::load(&path).map_err(|e| {
            Error::msg(format!(
                "NeoForge world snapshot {}: {e} (run /neoforge cmd soulshale-bridge dump <x1> <y1> <z1> <x2> <y2> <z2>)",
                path.display()
            ))
        })?;
        inv.reply(&Text::plain(format!(
            "NeoForge world: {}",
            snapshot.summary(16)
        )))?;
        Ok(1)
    }

    /// Schedules placing a (possibly dynamic/modded) block in Soulshale's own Rust world at the
    /// fixed probe position, after loading and force-loading chunk (0, 0).
    fn native_place_command(&self, block_text: &str, inv: &Invocation<'_>) -> Result<i32> {
        self.native_place_at(NATIVE_X, NATIVE_Y, NATIVE_Z, block_text, true, inv)
    }

    /// Schedules placing a block at explicit coordinates (`native place at <x> <y> <z> <block>`).
    fn native_place_at_command(
        &self,
        x: i32,
        y: i32,
        z: i32,
        block_text: &str,
        inv: &Invocation<'_>,
    ) -> Result<i32> {
        self.native_place_at(x, y, z, block_text, false, inv)
    }

    fn native_place_at(
        &self,
        x: i32,
        y: i32,
        z: i32,
        block_text: &str,
        force_chunk: bool,
        inv: &Invocation<'_>,
    ) -> Result<i32> {
        let block_text = block_text.trim();
        if block_text.is_empty() {
            return Err(Error::msg(
                "usage: /neoforge native place [at <x> <y> <z>] <blockState>",
            ));
        }
        let state = BlockState::parse(block_text)
            .map_err(|e| Error::msg(format!("unknown block state `{block_text}`: {e}")))?;
        let world = World::find("world").map_err(|e| Error::msg(format!("world `world`: {e}")))?;
        let handle = world.0;
        let label = block_text.to_owned();
        let (chunk_x, chunk_z) = (x.div_euclid(16), z.div_euclid(16));
        world
            .request_chunk(chunk_x, chunk_z, true, move |ctx| {
                let mut w = ctx.world(handle);
                // Forced chunks tick like entity-ticking chunks (Vanilla level 31), so the
                // generic block entity of the placed dynamic block ticks without a player near.
                if force_chunk && let Err(e) = w.set_force_loaded(chunk_x, chunk_z, true) {
                    warn!("NeoForge native: cannot force-load chunk ({chunk_x}, {chunk_z}): {e}");
                }
                let pos = BlockPos { x, y, z };
                match w.set_block(pos, state) {
                    Ok(changed) => info!(
                        "NeoForge native: placed {label} at ({x}, {y}, {z}) changed={changed}"
                    ),
                    Err(e) => {
                        warn!("NeoForge native: cannot place {label} at ({x}, {y}, {z}): {e}")
                    }
                }
                Ok(())
            })
            .map_err(|e| Error::msg(format!("native place schedule: {e}")))?;
        inv.reply(&Text::plain(format!(
            "NeoForge native: scheduled place `{block_text}` at ({x}, {y}, {z})"
        )))?;
        Ok(1)
    }

    /// Schedules reading the native probe position and logs the block state text.
    fn native_get_command(&self, inv: &Invocation<'_>) -> Result<i32> {
        self.native_get_at(NATIVE_X, NATIVE_Y, NATIVE_Z, true, inv)
    }

    /// Schedules reading an explicit position's block state text (`native get at <x> <y> <z>`).
    fn native_get_at_command(&self, x: i32, y: i32, z: i32, inv: &Invocation<'_>) -> Result<i32> {
        self.native_get_at(x, y, z, false, inv)
    }

    fn native_get_at(
        &self,
        x: i32,
        y: i32,
        z: i32,
        force_chunk: bool,
        inv: &Invocation<'_>,
    ) -> Result<i32> {
        let world = World::find("world").map_err(|e| Error::msg(format!("world `world`: {e}")))?;
        let handle = world.0;
        let (chunk_x, chunk_z) = (x.div_euclid(16), z.div_euclid(16));
        world
            .request_chunk(chunk_x, chunk_z, true, move |ctx| {
                let mut w = ctx.world(handle);
                if force_chunk && let Err(e) = w.set_force_loaded(chunk_x, chunk_z, true) {
                    warn!("NeoForge native: cannot force-load chunk ({chunk_x}, {chunk_z}): {e}");
                }
                let pos = BlockPos { x, y, z };
                match w.block(pos) {
                    Ok(state) => {
                        let text = state
                            .text()
                            .unwrap_or_else(|e| format!("<state text error: {e}>"));
                        let kind = state
                            .kind()
                            .map(|k| format!("{k:?}"))
                            .unwrap_or_else(|e| format!("<type error: {e}>"));
                        info!("NeoForge native: ({x}, {y}, {z}) is {text} ({kind})");
                    }
                    Err(e) => warn!("NeoForge native: cannot read ({x}, {y}, {z}): {e}"),
                }
                Ok(())
            })
            .map_err(|e| Error::msg(format!("native get schedule: {e}")))?;
        inv.reply(&Text::plain(format!(
            "NeoForge native: scheduled get at ({x}, {y}, {z})"
        )))?;
        Ok(1)
    }

    /// Creates an item stack of a (possibly dynamic/modded) item in the native server.
    fn native_item_command(&self, item_text: &str, inv: &Invocation<'_>) -> Result<i32> {
        let item_text = item_text.trim();
        if item_text.is_empty() {
            return Err(Error::msg("usage: /neoforge native item <itemId>"));
        }
        let stack = ItemStack::of(item_text, 1)
            .map_err(|e| Error::msg(format!("unknown item `{item_text}`: {e}")))?;
        let count = stack.count().unwrap_or(0);
        inv.reply(&Text::plain(format!(
            "NeoForge native item: {item_text} x{count} created"
        )))?;
        Ok(1)
    }

    /// Schedules reading the block entity data at the probe position as SNBT.
    fn native_be_get_command(&self, inv: &Invocation<'_>) -> Result<i32> {
        self.native_be_at(NATIVE_X, NATIVE_Y, NATIVE_Z, inv)
    }

    /// Schedules reading the block entity data at explicit coordinates (`native be at x y z`).
    fn native_be_at_command(&self, x: i32, y: i32, z: i32, inv: &Invocation<'_>) -> Result<i32> {
        self.native_be_at(x, y, z, inv)
    }

    fn native_be_at(&self, x: i32, y: i32, z: i32, inv: &Invocation<'_>) -> Result<i32> {
        let world = World::find("world").map_err(|e| Error::msg(format!("world `world`: {e}")))?;
        let handle = world.0;
        world
            .request_chunk(x.div_euclid(16), z.div_euclid(16), true, move |ctx| {
                let w = ctx.world(handle);
                let pos = BlockPos { x, y, z };
                match w.block_entity(pos) {
                    Ok(snbt) => info!("NeoForge native: block entity at ({x}, {y}, {z}) is {snbt}"),
                    Err(e) => warn!("NeoForge native: no block entity at ({x}, {y}, {z}): {e}"),
                }
                Ok(())
            })
            .map_err(|e| Error::msg(format!("native be schedule: {e}")))?;
        inv.reply(&Text::plain(format!(
            "NeoForge native: scheduled block entity read at ({x}, {y}, {z})"
        )))?;
        Ok(1)
    }

    /// Schedules merging SNBT into the block entity data at the probe position.
    fn native_be_merge_command(&self, snbt: &str, inv: &Invocation<'_>) -> Result<i32> {
        self.native_be_merge_at(NATIVE_X, NATIVE_Y, NATIVE_Z, snbt, inv)
    }

    /// Schedules merging SNBT into a block entity at explicit coordinates
    /// (`native be merge at <x> <y> <z> <snbt>`).
    fn native_be_merge_at_command(
        &self,
        x: i32,
        y: i32,
        z: i32,
        snbt: &str,
        inv: &Invocation<'_>,
    ) -> Result<i32> {
        self.native_be_merge_at(x, y, z, snbt, inv)
    }

    fn native_be_merge_at(
        &self,
        x: i32,
        y: i32,
        z: i32,
        snbt: &str,
        inv: &Invocation<'_>,
    ) -> Result<i32> {
        let snbt = snbt.trim().to_owned();
        if snbt.is_empty() {
            return Err(Error::msg(
                "usage: /neoforge native be merge [at <x> <y> <z>] <snbt>",
            ));
        }
        let world = World::find("world").map_err(|e| Error::msg(format!("world `world`: {e}")))?;
        let handle = world.0;
        let label = snbt.clone();
        world
            .request_chunk(x.div_euclid(16), z.div_euclid(16), true, move |ctx| {
                let w = ctx.world(handle);
                let pos = BlockPos { x, y, z };
                match w.merge_block_entity(pos, &label) {
                    Ok(()) => info!(
                        "NeoForge native: merged {label} into block entity at ({x}, {y}, {z})"
                    ),
                    Err(e) => warn!(
                        "NeoForge native: cannot merge into block entity at ({x}, {y}, {z}): {e}"
                    ),
                }
                Ok(())
            })
            .map_err(|e| Error::msg(format!("native be merge schedule: {e}")))?;
        inv.reply(&Text::plain(format!(
            "NeoForge native: scheduled block entity merge at ({x}, {y}, {z})"
        )))?;
        Ok(1)
    }
}

soulshale_plugin::export_plugin!(NeoForgeLayer);
