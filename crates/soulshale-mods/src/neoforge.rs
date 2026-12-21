//! NeoForge mod metadata (`META-INF/neoforge.mods.toml`, and the Forge `META-INF/mods.toml` of
//! the same shape).
//!
//! This is groundwork for a future NeoForge loader integration: Soulshale reads enough of the
//! descriptor to name the mods and their declared dependencies when it refuses such a jar in
//! `mods/`, and to document what a NeoForge integration would have to resolve. It does **not**
//! run NeoForge mods. See `docs/MOD_COMPATIBILITY.md`.

use toml::Value;

/// What a NeoForge dependency asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyKind {
    /// `type = "required"`.
    Required,
    /// `type = "optional"`.
    Optional,
    /// `type = "incompatible"`.
    Incompatible,
    /// `type = "discouraged"`.
    Discouraged,
}

impl DependencyKind {
    fn parse(text: &str) -> Result<Self, String> {
        match text.to_ascii_lowercase().as_str() {
            "required" => Ok(Self::Required),
            "optional" => Ok(Self::Optional),
            "incompatible" => Ok(Self::Incompatible),
            "discouraged" => Ok(Self::Discouraged),
            other => Err(format!("unknown NeoForge dependency type `{other}`")),
        }
    }

    /// The name as written in the descriptor.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Optional => "optional",
            Self::Incompatible => "incompatible",
            Self::Discouraged => "discouraged",
        }
    }
}

/// One `[[dependencies.<mod>]]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeoForgeDependency {
    /// The dependency's mod id (`neoforge`, `minecraft`, another mod, ...).
    pub mod_id: String,
    /// The kind of dependency.
    pub kind: DependencyKind,
    /// Maven-style version range (`[21.1.0,)`); empty when not given.
    pub version_range: String,
}

/// One `[[mods]]` entry with its dependencies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeoForgeMod {
    /// `modId`.
    pub mod_id: String,
    /// `version`.
    pub version: String,
    /// `displayName` (the mod id when absent).
    pub display_name: String,
    /// Dependencies declared for this mod id.
    pub dependencies: Vec<NeoForgeDependency>,
}

/// A NeoForge/Forge mod descriptor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeoForgeMetadata {
    /// `modLoader` (`javafml`, `lowcodefml`, ...).
    pub mod_loader: String,
    /// `loaderVersion` range.
    pub loader_version: String,
    /// The mods the jar declares.
    pub mods: Vec<NeoForgeMod>,
}

/// Parses the text of a `neoforge.mods.toml` / `mods.toml`.
pub fn parse(text: &str) -> Result<NeoForgeMetadata, String> {
    let root: toml::Table = text.parse().map_err(|e| format!("invalid TOML: {e}"))?;
    let mod_loader = root
        .get("modLoader")
        .and_then(Value::as_str)
        .unwrap_or("javafml")
        .to_owned();
    let loader_version = root
        .get("loaderVersion")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mods_table = root
        .get("mods")
        .and_then(Value::as_array)
        .ok_or("no `[[mods]]` entries")?;
    let dependencies = root.get("dependencies").and_then(Value::as_table);
    let mut mods = Vec::with_capacity(mods_table.len());
    for entry in mods_table {
        let Some(table) = entry.as_table() else {
            return Err("a `[[mods]]` entry is not a table".into());
        };
        let mod_id = table
            .get("modId")
            .and_then(Value::as_str)
            .ok_or("a `[[mods]]` entry has no `modId`")?
            .to_owned();
        let version = table
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let display_name = table
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or(&mod_id)
            .to_owned();
        let mut deps = Vec::new();
        if let Some(list) = dependencies
            .and_then(|deps| deps.get(&mod_id))
            .and_then(Value::as_array)
        {
            for dep in list {
                let Some(dep) = dep.as_table() else {
                    continue;
                };
                let Some(dep_id) = dep.get("modId").and_then(Value::as_str) else {
                    continue;
                };
                let kind = dep
                    .get("type")
                    .and_then(Value::as_str)
                    .map_or(Ok(DependencyKind::Required), DependencyKind::parse)?;
                deps.push(NeoForgeDependency {
                    mod_id: dep_id.to_owned(),
                    kind,
                    version_range: dep
                        .get("versionRange")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                });
            }
        }
        mods.push(NeoForgeMod {
            mod_id,
            version,
            display_name,
            dependencies: deps,
        });
    }
    if mods.is_empty() {
        return Err("no `[[mods]]` entries".into());
    }
    Ok(NeoForgeMetadata {
        mod_loader,
        loader_version,
        mods,
    })
}

impl NeoForgeMetadata {
    /// `id version` pairs joined for messages, e.g. `` `examplemod` 1.0.0 ``.
    pub fn describe_mods(&self) -> String {
        self.mods
            .iter()
            .map(|m| {
                if m.version.is_empty() {
                    format!("`{}`", m.mod_id)
                } else {
                    format!("`{}` {}", m.mod_id, m.version)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The version ranges the mods declare on `neoforge`/`forge` and `minecraft`.
    pub fn required_ranges(&self, loader_ids: &[&str]) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for m in &self.mods {
            for dep in &m.dependencies {
                let wanted = dep.kind == DependencyKind::Required
                    && (loader_ids.contains(&dep.mod_id.as_str()) || dep.mod_id == "minecraft");
                if wanted && !dep.version_range.is_empty() {
                    out.push((
                        m.mod_id.clone(),
                        dep.mod_id.clone(),
                        dep.version_range.clone(),
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
modLoader="javafml"
loaderVersion="[4,)"
license="MIT"

[[mods]]
modId="examplemod"
version="1.2.3"
displayName="Example Mod"

[[dependencies.examplemod]]
modId="neoforge"
type="required"
versionRange="[21.1.0,)"
ordering="NONE"
side="BOTH"

[[dependencies.examplemod]]
modId="minecraft"
type="required"
versionRange="[1.21.1,1.21.2)"

[[dependencies.examplemod]]
modId="othermod"
type="optional"
versionRange="[1.0,)"
"#;

    #[test]
    fn parses_mods_and_dependencies() {
        let meta = parse(SAMPLE).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(meta.mod_loader, "javafml");
        assert_eq!(meta.loader_version, "[4,)");
        assert_eq!(meta.mods.len(), 1);
        let m = &meta.mods[0];
        assert_eq!(m.mod_id, "examplemod");
        assert_eq!(m.version, "1.2.3");
        assert_eq!(m.display_name, "Example Mod");
        assert_eq!(m.dependencies.len(), 3);
        assert_eq!(m.dependencies[0].kind, DependencyKind::Required);
        assert_eq!(m.dependencies[2].kind, DependencyKind::Optional);
        assert_eq!(meta.describe_mods(), "`examplemod` 1.2.3");
        let ranges = meta.required_ranges(&["neoforge", "forge"]);
        assert_eq!(
            ranges,
            vec![
                (
                    "examplemod".to_owned(),
                    "neoforge".to_owned(),
                    "[21.1.0,)".to_owned()
                ),
                (
                    "examplemod".to_owned(),
                    "minecraft".to_owned(),
                    "[1.21.1,1.21.2)".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn rejects_broken_descriptors() {
        assert!(parse("not toml = [").is_err());
        assert!(parse("modLoader=\"javafml\"").is_err());
        assert!(parse("[[mods]]\nversion=\"1\"\n").is_err());
        let bad_type = SAMPLE.replace("type=\"optional\"", "type=\"sometimes\"");
        assert!(parse(&bad_type).is_err());
    }
}
