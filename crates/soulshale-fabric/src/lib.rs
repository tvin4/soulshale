//! The JVM side of Soulshale's Fabric layer.
//!
//! Fabric Loader runs in its own JVM process (unmodified, version 0.20.1 for Minecraft 1.21.1)
//! with a Soulshale game provider instead of Minecraft's own server classes. This crate
//! provisions the pinned runtime jars, starts that JVM, speaks the line-delimited JSON bridge
//! with it, and builds the Java bridge sources of `java/fabric-bridge` into the launcher and
//! bridge jars. The Rust core stays the owner of the game: mods reach the server only through
//! the bridge, which the in-server plugin (`soulshale-fabric-layer`) connects to the plugin API.
//!
//! See `docs/ARCHITECTURE_JAVA_BRIDGE.md` for the design and the alternatives.

#![forbid(unsafe_code)]

pub mod build;
pub mod host;
pub mod runtime;

pub use host::{FabricHost, HostConfig, LogHandler, RequestHandler};
pub use runtime::{RuntimeManifest, ensure_runtime_in, manifest};
