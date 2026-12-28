//! Prototype NeoForge mod layer for the Soulshale 1.21.1 port.
//!
//! This crate is the first, deliberately small step towards NeoForge support: it pins and
//! verifies the real NeoForge/FML annotation jar, the real NeoForge event bus (`net.neoforged:bus`)
//! and ASM, resolves `mods/*.jar` descriptors (`META-INF/neoforge.mods.toml`) against the built-in
//! NeoForge `21.1.268` / Minecraft `1.21.1`, and builds/starts a minimal JVM host that scans mod
//! class files for `@Mod` and `@EventBusSubscriber`, injects the real `IEventBus` into mod
//! constructors and posts events on it.
//!
//! The crate has two execution paths:
//! - the prototype sidecar host (`build`, `runtime`): pinned NeoForge/FML/bus jars, FML's
//!   `ModDiscoverer`, and a JVM that constructs `@Mod` classes and posts events on the real
//!   `EventBus`; it has no transformed Minecraft classes;
//! - the official server runtime (`official`): downloads the SHA-256-pinned official NeoForge
//!   21.1.268 installer, installs the patched Minecraft 1.21.1 server into a cache folder and
//!   launches it with genuine ModLauncher/FML and real mods from `mods/` (verified with
//!   unmodified Create 6.0.10 on 1.21.1). This runs a separate official NeoForge server process;
//!   it is not yet bridged into the Rust server's world.

#![forbid(unsafe_code)]
#![allow(
    clippy::doc_markdown,
    reason = "product names such as NeoForge and FML are written as they are"
)]

pub mod bridge;
pub mod build;
pub mod official;
pub mod resolve;
pub mod runtime;
