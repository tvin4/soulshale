//! Prototype NeoForge mod layer for the Soulshale 1.21.1 port.
//!
//! This crate is the first, deliberately small step towards NeoForge support: it pins and
//! verifies the real NeoForge/FML annotation jar, the real NeoForge event bus (`net.neoforged:bus`)
//! and ASM, resolves `mods/*.jar` descriptors (`META-INF/neoforge.mods.toml`) against the built-in
//! NeoForge `21.1.268` / Minecraft `1.21.1`, and builds/starts a minimal JVM host that scans mod
//! class files for `@Mod` and `@EventBusSubscriber`, injects the real `IEventBus` into mod
//! constructors and posts events on it.
//!
//! It is **not** a full NeoForge loader: there is no ModLauncher, no FML mod discovery, no
//! access transformers and no transformed Minecraft classes, so real published mods that touch
//! Minecraft or FML internals do not run yet.

#![forbid(unsafe_code)]
#![allow(
    clippy::doc_markdown,
    reason = "product names such as NeoForge and FML are written as they are"
)]

pub mod build;
pub mod resolve;
pub mod runtime;
