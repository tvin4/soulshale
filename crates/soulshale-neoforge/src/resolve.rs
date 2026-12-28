//! Resolution of NeoForge mods for the prototype loader: scans `mods/*.jar`, reads
//! `META-INF/neoforge.mods.toml` through `soulshale-mods`, checks required dependencies against
//! the built-in NeoForge `21.1.268` / Minecraft `1.21.1` and against the other resolved mods.
//!
//! This is the prototype's metadata half; it does not run ModLauncher or FML's own dependency
//! resolver, and only `javafml` mods are accepted.

use std::path::{Path, PathBuf};

use soulshale_mods::jar::{self, JarKind, MAX_METADATA_BYTES};
use soulshale_mods::neoforge::{DependencyKind, NeoForgeMetadata};
use soulshale_mods::version::Version;
use soulshale_platform::fs;

use crate::runtime::{MINECRAFT_VERSION, NEOFORGE_VERSION};

/// The descriptor path of a NeoForge 1.20.5+ mod jar.
pub const DESCRIPTOR: &str = "META-INF/neoforge.mods.toml";

/// One resolved NeoForge mod (one `[[mods]]` entry) and the jar that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedNeoForgeMod {
    /// Mod id (`modId`).
    pub mod_id: String,
    /// Declared version.
    pub version: String,
    /// Display name.
    pub display_name: String,
    /// The jar file holding the mod.
    pub jar: PathBuf,
    /// The parsed descriptor of the jar.
    pub metadata: NeoForgeMetadata,
}

/// The result of resolving `mods/` for the NeoForge prototype.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeoForgeResolution {
    /// Resolved mods in deterministic order.
    pub mods: Vec<ResolvedNeoForgeMod>,
    /// Jar files that were not NeoForge jars (ignored with a note).
    pub skipped: Vec<String>,
}

impl NeoForgeResolution {
    /// `--mod <jar>|<modId>|<version>` arguments for the Java host.
    pub fn host_args(&self) -> Vec<String> {
        let mut args = Vec::with_capacity(self.mods.len() * 2);
        for m in &self.mods {
            args.push("--mod".to_owned());
            args.push(format!("{}|{}|{}", m.jar.display(), m.mod_id, m.version));
        }
        args
    }
}

/// Resolves `<server_root>/mods`.
pub fn resolve_server(server_root: &Path) -> Result<NeoForgeResolution, Vec<String>> {
    resolve_in(&server_root.join("mods"))
}

/// Resolves the NeoForge jars in `mods_dir`.
pub fn resolve_in(mods_dir: &Path) -> Result<NeoForgeResolution, Vec<String>> {
    let mut errors = Vec::new();
    let mut skipped = Vec::new();
    let jars = match list_jars(mods_dir) {
        Ok(jars) => jars,
        Err(e) => return Err(vec![format!("{}: {e}", mods_dir.display())]),
    };

    let mut mods: Vec<ResolvedNeoForgeMod> = Vec::new();
    for jar_path in jars {
        let name = jar_path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let read = match jar::read_file(&jar_path) {
            Ok(read) => read,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        if read.parsed.kind != JarKind::NeoForge {
            skipped.push(format!(
                "{name}: {} jar skipped (not a NeoForge mod)",
                read.parsed.kind.describe()
            ));
            continue;
        }
        let text = match jar::read_text_entry(&jar_path, DESCRIPTOR, MAX_METADATA_BYTES) {
            Ok(text) => text,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        let metadata = match soulshale_mods::neoforge::parse(&text) {
            Ok(metadata) => metadata,
            Err(e) => {
                errors.push(format!("{name}: {DESCRIPTOR}: {e}"));
                continue;
            }
        };
        if metadata.mod_loader != "javafml" {
            errors.push(format!(
                "{name}: modLoader `{}` is not supported by the prototype (only `javafml`)",
                metadata.mod_loader
            ));
            continue;
        }
        for m in &metadata.mods {
            if mods.iter().any(|existing| existing.mod_id == m.mod_id) {
                errors.push(format!(
                    "{name}: duplicate NeoForge mod id `{}` (also declared by {})",
                    m.mod_id,
                    mods.iter()
                        .find(|existing| existing.mod_id == m.mod_id)
                        .map_or_else(String::new, |e| e.jar.display().to_string())
                ));
                continue;
            }
            mods.push(ResolvedNeoForgeMod {
                mod_id: m.mod_id.clone(),
                version: m.version.clone(),
                display_name: m.display_name.clone(),
                jar: jar_path.clone(),
                metadata: metadata.clone(),
            });
        }
    }

    for m in &mods {
        let Some(entry) = m
            .metadata
            .mods
            .iter()
            .find(|entry| entry.mod_id == m.mod_id)
        else {
            continue;
        };
        for dep in &entry.dependencies {
            if dep.kind != DependencyKind::Required {
                continue;
            }
            let range = dep.version_range.trim();
            match dep.mod_id.as_str() {
                "neoforge" => {
                    if let Err(e) = check_builtin(range, NEOFORGE_VERSION) {
                        errors.push(format!(
                            "mod `{}` requires neoforge `{range}`: {e} (built-in {NEOFORGE_VERSION})",
                            m.mod_id
                        ));
                    }
                }
                "forge" => errors.push(format!(
                    "mod `{}` requires `forge`; this is a NeoForge prototype, Forge is not supported",
                    m.mod_id
                )),
                "minecraft" => {
                    if let Err(e) = check_builtin(range, MINECRAFT_VERSION) {
                        errors.push(format!(
                            "mod `{}` requires minecraft `{range}`: {e} (built-in {MINECRAFT_VERSION})",
                            m.mod_id
                        ));
                    }
                }
                "java" | "fml" => {}
                other => {
                    if let Some(target) = mods.iter().find(|cand| cand.mod_id == other) {
                        if !range.is_empty() {
                            match check_builtin(range, &target.version) {
                                Ok(()) => {}
                                Err(e) => errors.push(format!(
                                    "mod `{}` requires `{other}` `{range}`, but {} is {}: {e}",
                                    m.mod_id, target.mod_id, target.version
                                )),
                            }
                        }
                    } else {
                        errors.push(format!(
                            "mod `{}` requires missing dependency `{other}` `{range}`",
                            m.mod_id
                        ));
                    }
                }
            }
        }
    }

    if errors.is_empty() {
        Ok(NeoForgeResolution { mods, skipped })
    } else {
        Err(errors)
    }
}

fn list_jars(mods_dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(mods_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Discovers the NeoForge jars in `mods_dir` without validating their dependencies.
///
/// The official NeoForge runtime runs FML's own discovery and dependency resolution (including
/// jar-in-jar libraries and dependency `side` handling), so the server only needs the top-level
/// jars and their declared mod ids before handing the folder to the official install.
pub fn discover_in(mods_dir: &Path) -> Result<NeoForgeResolution, Vec<String>> {
    let mut errors = Vec::new();
    let mut skipped = Vec::new();
    let jars = match list_jars(mods_dir) {
        Ok(jars) => jars,
        Err(e) => return Err(vec![format!("{}: {e}", mods_dir.display())]),
    };
    let mut mods = Vec::new();
    for jar_path in jars {
        let name = jar_path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let read = match jar::read_file(&jar_path) {
            Ok(read) => read,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        if read.parsed.kind != JarKind::NeoForge {
            skipped.push(format!(
                "{name}: {} jar skipped (not a NeoForge mod)",
                read.parsed.kind.describe()
            ));
            continue;
        }
        let text = match jar::read_text_entry(&jar_path, DESCRIPTOR, MAX_METADATA_BYTES) {
            Ok(text) => text,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        let metadata = match soulshale_mods::neoforge::parse(&text) {
            Ok(metadata) => metadata,
            Err(e) => {
                errors.push(format!("{name}: {DESCRIPTOR}: {e}"));
                continue;
            }
        };
        for m in &metadata.mods {
            mods.push(ResolvedNeoForgeMod {
                mod_id: m.mod_id.clone(),
                version: m.version.clone(),
                display_name: m.display_name.clone(),
                jar: jar_path.clone(),
                metadata: metadata.clone(),
            });
        }
    }
    if errors.is_empty() {
        Ok(NeoForgeResolution { mods, skipped })
    } else {
        Err(errors)
    }
}

fn check_builtin(range: &str, version: &str) -> Result<(), String> {
    let parsed = Version::parse(version).map_err(|e| e.to_string())?;
    if maven_range_matches(range, &parsed)? {
        Ok(())
    } else {
        Err(format!("version {version} is outside the range `{range}`"))
    }
}

/// Whether `version` satisfies a Maven-style version range: exact `1.0.0`, or an interval
/// `[lower,upper)`, `(lower,upper]`, `[lower,)`, `(,upper]`, `[exact]`.
pub fn maven_range_matches(range: &str, version: &Version) -> Result<bool, String> {
    let range = range.trim();
    if range.is_empty() {
        return Ok(true);
    }
    let first = range.chars().next().unwrap_or(' ');
    let last = range.chars().last().unwrap_or(' ');
    if first == '[' || first == '(' {
        if last != ']' && last != ')' {
            return Err(format!("invalid version range `{range}`"));
        }
        let inclusive_low = first == '[';
        let inclusive_high = last == ']';
        let inner = &range[1..range.len() - 1];
        let Some((low, high)) = inner.split_once(',') else {
            if !inclusive_low || !inclusive_high {
                return Err(format!("invalid version range `{range}`"));
            }
            let exact = Version::parse(inner.trim()).map_err(|e| e.to_string())?;
            return Ok(version == &exact);
        };
        let low = low.trim();
        if !low.is_empty() {
            let bound = Version::parse(low).map_err(|e| e.to_string())?;
            let ok = if inclusive_low {
                version >= &bound
            } else {
                version > &bound
            };
            if !ok {
                return Ok(false);
            }
        }
        let high = high.trim();
        if !high.is_empty() {
            let bound = Version::parse(high).map_err(|e| e.to_string())?;
            let ok = if inclusive_high {
                version <= &bound
            } else {
                version < &bound
            };
            if !ok {
                return Ok(false);
            }
        }
        Ok(true)
    } else {
        let exact = Version::parse(range).map_err(|e| e.to_string())?;
        Ok(version == &exact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_ranges_match_interval_and_exact_forms() {
        let v = |s| Version::parse(s).unwrap_or_else(|e| panic!("{e}"));
        assert!(maven_range_matches("[21.1.0,)", &v("21.1.268")).unwrap_or(false));
        assert!(!maven_range_matches("[21.2.0,)", &v("21.1.268")).unwrap_or(true));
        assert!(maven_range_matches("[1.21.1,1.21.2)", &v("1.21.1")).unwrap_or(false));
        assert!(!maven_range_matches("[1.21.1,1.21.2)", &v("1.21.2")).unwrap_or(true));
        assert!(maven_range_matches("(1.0,2.0]", &v("2.0")).unwrap_or(false));
        assert!(!maven_range_matches("(1.0,2.0]", &v("1.0")).unwrap_or(true));
        assert!(maven_range_matches("[1.0.0]", &v("1.0")).unwrap_or(false));
        assert!(maven_range_matches("1.0.0", &v("1.0")).unwrap_or(false));
        assert!(maven_range_matches("", &v("1.0")).unwrap_or(false));
        assert!(maven_range_matches("[broken", &v("1.0")).is_err());
    }
}
