//! `fabric.mod.json` (schema version 1) as Fabric Loader reads it: identity, environment,
//! entry points, Mixin configurations, access wideners, nested jars and dependencies.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::version::{Version, VersionPredicate};

/// The side of the game a mod declares itself for (`"environment"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    /// `"*"` (the default): both sides.
    Universal,
    /// `"client"`: skipped on a dedicated server, as Fabric Loader does.
    Client,
    /// `"server"`: only the server side.
    Server,
}

impl Environment {
    /// Parses the `environment` field.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "*" => Ok(Self::Universal),
            "client" => Ok(Self::Client),
            "server" => Ok(Self::Server),
            other => Err(format!(
                "invalid environment `{other}` (expected \"*\", \"client\" or \"server\")"
            )),
        }
    }

    /// The name as written in `fabric.mod.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Universal => "*",
            Self::Client => "client",
            Self::Server => "server",
        }
    }
}

/// One Mixin configuration of a mod (`"mixins"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixinConfig {
    /// Path of the configuration inside the jar (or of the mod).
    pub config: String,
    /// Environment of the configuration, if limited.
    pub environment: Option<Environment>,
}

/// One `fabric.mod.json`, validated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FabricMetadata {
    /// Schema version; only 1 is supported.
    pub schema_version: u32,
    /// Mod id (`[a-z][a-z0-9-_]{1,63}`).
    pub id: String,
    /// Mod version as written (a valid version number).
    pub version: String,
    /// Display name (the id when absent).
    pub name: String,
    /// Description, empty when absent.
    pub description: String,
    /// Declared environment.
    pub environment: Environment,
    /// Entry points by key (`main`, `server`, `client`, `preLaunch`, ...): class names (the
    /// value of each entry; custom language adapters would be applied by Fabric Loader itself).
    pub entrypoints: BTreeMap<String, Vec<String>>,
    /// Mixin configurations.
    pub mixins: Vec<MixinConfig>,
    /// Access widener file, if declared.
    pub access_widener: Option<String>,
    /// Nested jars (`"jars"`), as paths inside this jar.
    pub jars: Vec<String>,
    /// Required mods: mod id to version predicates (each listed predicate must match).
    pub depends: BTreeMap<String, Vec<String>>,
    /// Mods that must not be present with a matching version.
    pub breaks: BTreeMap<String, Vec<String>>,
    /// Mods that conflict when present with a matching version.
    pub conflicts: BTreeMap<String, Vec<String>>,
    /// Mods recommended (warned about when missing).
    pub recommends: BTreeMap<String, Vec<String>>,
    /// Mods suggested (informational).
    pub suggests: BTreeMap<String, Vec<String>>,
    /// Additional mod ids this mod provides.
    pub provides: Vec<String>,
}

impl FabricMetadata {
    /// Parses and validates the text of a `fabric.mod.json`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
        let object = root
            .as_object()
            .ok_or("fabric.mod.json must hold a JSON object")?;

        let schema_version = object
            .get("schemaVersion")
            .and_then(Value::as_u64)
            .ok_or("`schemaVersion` is missing or not a number")?;
        if schema_version != 1 {
            return Err(format!(
                "unsupported schemaVersion {schema_version} (only 1 is supported)"
            ));
        }
        let id = required_string(object, "id")?.to_owned();
        validate_mod_id(&id)?;
        let version = required_string(object, "version")?.to_owned();
        Version::parse(&version).map_err(|e| format!("`version` is not a valid version: {e}"))?;
        let name = optional_string(object, "name")?.unwrap_or(&id).to_owned();
        let description = optional_string(object, "description")?
            .unwrap_or("")
            .to_owned();
        let environment = match optional_string(object, "environment")? {
            Some(value) => Environment::parse(value)?,
            None => Environment::Universal,
        };

        let mut entrypoints = BTreeMap::new();
        if let Some(value) = object.get("entrypoints") {
            let map = value.as_object().ok_or("`entrypoints` must be an object")?;
            for (key, value) in map {
                let list = value
                    .as_array()
                    .ok_or_else(|| format!("entrypoints.`{key}` must be an array"))?;
                let mut entries = Vec::new();
                for item in list {
                    let class = match item {
                        Value::String(text) => text.clone(),
                        Value::Object(entry) => entry
                            .get("value")
                            .and_then(Value::as_str)
                            .ok_or_else(|| format!("entrypoints.`{key}` object without `value`"))?
                            .to_owned(),
                        _ => {
                            return Err(format!(
                                "entrypoints.`{key}` entries must be strings or objects"
                            ));
                        }
                    };
                    entries.push(class);
                }
                entrypoints.insert(key.clone(), entries);
            }
        }

        let mixins = parse_mixins(object.get("mixins"))?;
        let access_widener = optional_string(object, "accessWidener")?.map(str::to_owned);
        let jars = parse_jars(object.get("jars"))?;

        let depends = parse_dependencies(object, "depends")?;
        let breaks = parse_dependencies(object, "breaks")?;
        let conflicts = parse_dependencies(object, "conflicts")?;
        let recommends = parse_dependencies(object, "recommends")?;
        let suggests = parse_dependencies(object, "suggests")?;

        let mut provides = Vec::new();
        if let Some(value) = object.get("provides") {
            let list = value.as_array().ok_or("`provides` must be an array")?;
            for item in list {
                let provided = item
                    .as_str()
                    .ok_or("`provides` entries must be strings")?
                    .to_owned();
                validate_mod_id(&provided)?;
                provides.push(provided);
            }
        }

        Ok(Self {
            schema_version: schema_version as u32,
            id,
            version,
            name,
            description,
            environment,
            entrypoints,
            mixins,
            access_widener,
            jars,
            depends,
            breaks,
            conflicts,
            recommends,
            suggests,
            provides,
        })
    }

    /// The class names of the entry points of `key` (`main`, `server`, ...).
    pub fn entry_points(&self, key: &str) -> &[String] {
        self.entrypoints.get(key).map_or(&[], Vec::as_slice)
    }

    /// All dependency maps together with their kind, for diagnostics.
    pub fn dependency_groups(&self) -> [(&'static str, &BTreeMap<String, Vec<String>>); 5] {
        [
            ("depends", &self.depends),
            ("breaks", &self.breaks),
            ("conflicts", &self.conflicts),
            ("recommends", &self.recommends),
            ("suggests", &self.suggests),
        ]
    }
}

/// Checks a mod id against Fabric's rule: lower-case letter first, then letters, digits, `_`, `-`.
pub fn validate_mod_id(id: &str) -> Result<(), String> {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return Err("mod id is empty".into());
    };
    if !first.is_ascii_lowercase() {
        return Err(format!(
            "invalid mod id `{id}`: it must start with a lower-case letter"
        ));
    }
    let count = id.chars().count();
    if !(2..=64).contains(&count) {
        return Err(format!(
            "invalid mod id `{id}`: it must be 2 to 64 characters long"
        ));
    }
    if let Some(bad) =
        chars.find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-'))
    {
        return Err(format!(
            "invalid mod id `{id}`: `{bad}` is not allowed (lower-case letters, digits, `_`, `-`)"
        ));
    }
    Ok(())
}

fn required_string<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
) -> Result<&'a str, String> {
    match object.get(key) {
        Some(Value::String(text)) if !text.is_empty() => Ok(text),
        Some(Value::String(_)) => Err(format!("`{key}` is empty")),
        Some(_) => Err(format!("`{key}` must be a string")),
        None => Err(format!("`{key}` is missing")),
    }
}

fn optional_string<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<&'a str>, String> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(format!("`{key}` must be a string")),
    }
}

fn parse_mixins(value: Option<&Value>) -> Result<Vec<MixinConfig>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let list = value.as_array().ok_or("`mixins` must be an array")?;
    let mut out = Vec::new();
    for item in list {
        match item {
            Value::String(config) => out.push(MixinConfig {
                config: config.clone(),
                environment: None,
            }),
            Value::Object(entry) => {
                let config = entry
                    .get("config")
                    .and_then(Value::as_str)
                    .ok_or("a `mixins` object needs a string `config`")?
                    .to_owned();
                let environment = match entry.get("environment") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(Environment::parse(text)?),
                    Some(_) => return Err("a `mixins` environment must be a string".into()),
                };
                out.push(MixinConfig {
                    config,
                    environment,
                });
            }
            _ => return Err("`mixins` entries must be strings or objects".into()),
        }
    }
    Ok(out)
}

fn parse_jars(value: Option<&Value>) -> Result<Vec<String>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let list = value.as_array().ok_or("`jars` must be an array")?;
    let mut out = Vec::new();
    for item in list {
        let file = item
            .get("file")
            .and_then(Value::as_str)
            .ok_or("a `jars` entry needs a string `file`")?;
        let archive = file.strip_prefix('/').unwrap_or(file);
        let mut parts = archive.split('/');
        if archive.is_empty()
            || archive.contains('\\')
            || archive.contains(':')
            || parts.any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err(format!("invalid nested jar path `{file}`"));
        }
        if !out.iter().any(|existing| existing == file) {
            out.push(file.to_owned());
        }
    }
    Ok(out)
}

fn parse_dependencies(
    object: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let Some(value) = object.get(key) else {
        return Ok(BTreeMap::new());
    };
    let map = value
        .as_object()
        .ok_or_else(|| format!("`{key}` must be an object"))?;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (mod_id, predicates) in map {
        let list: Vec<String> = match predicates {
            Value::String(text) => vec![text.clone()],
            Value::Array(items) => {
                let mut list = Vec::new();
                for item in items {
                    list.push(
                        item.as_str()
                            .ok_or_else(|| {
                                format!("`{key}.{mod_id}` must hold strings or arrays of strings")
                            })?
                            .to_owned(),
                    );
                }
                list
            }
            _ => {
                return Err(format!(
                    "`{key}.{mod_id}` must be a version predicate string or an array of them"
                ));
            }
        };
        if list.is_empty() {
            return Err(format!("`{key}.{mod_id}` has no version predicate"));
        }
        out.entry(mod_id.clone()).or_default().extend(list);
    }
    Ok(out)
}

/// The entry point keys a dedicated server invokes (`preLaunch` is invoked by Fabric Loader).
pub const SERVER_ENTRYPOINT_KEYS: [&str; 2] = ["main", "server"];

/// The union of all entry point keys a mod declares, sorted.
pub fn all_entrypoint_keys(metadata: &FabricMetadata) -> BTreeSet<String> {
    metadata.entrypoints.keys().cloned().collect()
}

/// Checks that every version predicate of a dependency map parses; used by the resolver to
/// report malformed metadata before any mod runs.
pub fn validate_predicates(
    metadata: &FabricMetadata,
) -> Result<Vec<(String, String, VersionPredicate)>, String> {
    let mut out = Vec::new();
    for (kind, map) in metadata.dependency_groups() {
        for (mod_id, predicates) in map {
            for raw in predicates {
                let parsed = VersionPredicate::parse(raw).map_err(|e| {
                    format!(
                        "{}: `{kind}.{mod_id}` has an invalid version predicate: {e}",
                        metadata.id
                    )
                })?;
                out.push((kind.to_owned(), mod_id.clone(), parsed));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "schemaVersion": 1,
      "id": "example-mod",
      "version": "1.2.3",
      "name": "Example",
      "environment": "server",
      "entrypoints": {"main": ["a.B"], "server": [{"adapter": "default", "value": "a.C"}]},
      "mixins": ["example.mixins.json", {"config": "extra.mixins.json", "environment": "server"}],
      "jars": [{"file": "META-INF/jars/inner.jar"}],
      "depends": {"fabricloader": ">=0.16.0", "minecraft": ["~1.21.1", ">=1.21"]},
      "provides": ["example-alias"]
    }"#;

    #[test]
    fn parses_a_complete_descriptor() {
        let meta = FabricMetadata::parse(SAMPLE).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(meta.id, "example-mod");
        assert_eq!(meta.version, "1.2.3");
        assert_eq!(meta.environment, Environment::Server);
        assert_eq!(meta.entry_points("main"), ["a.B"]);
        assert_eq!(meta.entry_points("server"), ["a.C"]);
        assert_eq!(meta.mixins.len(), 2);
        assert_eq!(meta.mixins[1].environment, Some(Environment::Server));
        assert_eq!(meta.jars, ["META-INF/jars/inner.jar"]);
        assert_eq!(meta.depends["minecraft"].len(), 2);
        assert_eq!(meta.provides, ["example-alias"]);
        assert!(validate_predicates(&meta).is_ok());
    }

    #[test]
    fn rejects_invalid_descriptors() {
        assert!(FabricMetadata::parse("not json").is_err());
        assert!(
            FabricMetadata::parse(r#"{"schemaVersion": 2, "id": "ab", "version": "1.0.0"}"#)
                .is_err()
        );
        assert!(
            FabricMetadata::parse(r#"{"schemaVersion": 1, "id": "Bad", "version": "1.0.0"}"#)
                .is_err()
        );
        assert!(
            FabricMetadata::parse(
                r#"{"schemaVersion": 1, "id": "ok", "version": "not a version"}"#
            )
            .is_err()
        );
        assert!(
            FabricMetadata::parse(
                r#"{"schemaVersion": 1, "id": "ok", "version": "1.0.0", "environment": "both"}"#
            )
            .is_err()
        );
        assert!(FabricMetadata::parse(r#"{"schemaVersion": 1, "id": "ok", "version": "1.0.0", "jars": [{"file": "../evil.jar"}]}"#).is_err());
        let bad_predicate = FabricMetadata::parse(
            r#"{"schemaVersion": 1, "id": "ok", "version": "1.0.0", "depends": {"minecraft": ">=1.0 <"}}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(validate_predicates(&bad_predicate).is_err());
    }

    #[test]
    fn entry_point_shapes() {
        let meta = FabricMetadata::parse(SAMPLE).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(all_entrypoint_keys(&meta).len(), 2);
        assert_eq!(metadata_without_entrypoints().entrypoints.len(), 0);
    }

    fn metadata_without_entrypoints() -> FabricMetadata {
        FabricMetadata::parse(r#"{"schemaVersion": 1, "id": "plain", "version": "0.1.0"}"#)
            .unwrap_or_else(|e| panic!("{e}"))
    }
}
