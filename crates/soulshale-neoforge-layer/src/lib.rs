//! The Soulshale NeoForge layer plugin (`plugins/neoforge/`), prototype.
//!
//! On `load` it resolves the NeoForge jars in `mods/` (`META-INF/neoforge.mods.toml`), downloads
//! the pinned NeoForge annotation/event-bus runtime if needed, starts the sidecar
//! `NeoForgeHost` JVM and exposes the loaded `@Mod` classes through `/neoforge`. `/neoforge post
//! <eventClass> <arg>` posts an event on the real NeoForge `EventBus`.
//!
//! This is a prototype: there is no ModLauncher/FML, no transformed Minecraft classes and no
//! block/item/registry bridge yet. Without NeoForge mods in `mods/` no JVM is started.

#![forbid(unsafe_code)]
#![allow(
    clippy::doc_markdown,
    reason = "product names such as NeoForge and FML are written as they are"
)]

mod host;
mod settings;

use std::sync::Arc;
use std::time::Duration;

use soulshale_neoforge::build::build_host;
use soulshale_neoforge::resolve::resolve_in;
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{error, info, warn, Invocation};

use host::{HostConfig, NeoForgeHostProcess};
use settings::Settings;

const READY_TIMEOUT: Duration = Duration::from_secs(120);
const HEAP_MB: u32 = 256;

/// The NeoForge layer plugin state.
pub struct NeoForgeLayer {
    host: Option<NeoForgeHostProcess>,
    mods: Vec<String>,
}

impl Plugin for NeoForgeLayer {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        let settings = Settings::from_env().map_err(Error::msg)?;
        let resolution = match resolve_in(&settings.mods_dir) {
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
        };
        for skipped in &resolution.skipped {
            info!("NeoForge: {skipped}");
        }
        if resolution.mods.is_empty() {
            info!(
                "NeoForge: no NeoForge mods in {}; the JVM is not started",
                settings.mods_dir.display()
            );
            return Ok(Self {
                host: None,
                mods: Vec::new(),
            });
        }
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
        let host = NeoForgeHostProcess::start(&config, READY_TIMEOUT)
            .map_err(|e| Error::msg(format!("NeoForge JVM: {e}")))?;
        let mods: Vec<String> = resolution
            .mods
            .iter()
            .map(|m| format!("{} {} ({})", m.mod_id, m.version, m.display_name))
            .collect();
        info!(
            "NeoForge prototype: loaded {} mod(s): {}",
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
                )),
        )?;
        Ok(Self {
            host: Some(host),
            mods,
        })
    }

    fn disable(&mut self, _ctx: &Ctx<'_>) -> Result<()> {
        if let Some(host) = self.host.take() {
            info!(
                "NeoForge: stopping the JVM with {} mod(s) loaded",
                self.mods.len()
            );
            if let Err(e) = host.shutdown(Duration::from_secs(5)) {
                warn!("NeoForge: {e}");
            }
        }
        Ok(())
    }
}

impl NeoForgeLayer {
    fn list_text(&self) -> String {
        if self.mods.is_empty() {
            "NeoForge prototype: no mods loaded".to_owned()
        } else {
            format!("NeoForge prototype: {}", self.mods.join(", "))
        }
    }

    fn post_command(&mut self, args_line: &str, inv: &Invocation<'_>) -> Result<i32> {
        let line = args_line.trim();
        let (event_class, arg) = line.split_once(' ').unwrap_or((line, ""));
        if event_class.is_empty() {
            return Err(Error::msg("usage: /neoforge post <eventClass> [arg]"));
        }
        let Some(host) = self.host.as_mut() else {
            return Err(Error::msg("the NeoForge layer has no running JVM"));
        };
        let value = host
            .post(event_class, arg)
            .map_err(|e| Error::msg(format!("NeoForge post {event_class}: {e}")))?;
        inv.reply(&Text::plain(format!("NeoForge event: {value}")))?;
        Ok(1)
    }
}

soulshale_plugin::export_plugin!(NeoForgeLayer);
