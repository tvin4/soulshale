//! Java mod support for Soulshale, separate from native, WebAssembly and Bukkit/Paper plugins.
//!
//! This crate finds mod jars in `mods/`, reads and validates Fabric's `fabric.mod.json`, follows
//! nested jars (`Jar-in-Jar`), resolves dependencies and conflicts against built-in mods
//! (`minecraft`, `fabricloader`, `java`) in a deterministic order, and checks operator pins.
//! It knows no game state and starts no Java: the JVM side of the Fabric layer lives in
//! `soulshale-fabric`, the in-server plugin in `soulshale-fabric-layer`.
//!
//! Other ecosystems share the `.jar` extension but not the format: NeoForge, Forge and
//! Bukkit/Paper jars are recognised and refused with a message that names the right place (or
//! the missing loader support), never loaded as Fabric mods.

#![forbid(unsafe_code)]
#![allow(
    clippy::doc_markdown,
    reason = "product names such as NeoForge are written as they are"
)]

pub mod jar;
pub mod metadata;
pub mod neoforge;
pub mod resolve;
pub mod version;

pub use jar::{JarKind, classify};
pub use metadata::{Environment, FabricMetadata};
pub use neoforge::{DependencyKind, NeoForgeDependency, NeoForgeMetadata, NeoForgeMod};
pub use resolve::{
    BuiltinMods, ModSource, Resolution, ResolveOptions, ResolvedMod, SkippedMod, parse_pins,
    resolve,
};
pub use version::{Version, VersionPredicate};
