//! Where the Fabric layer looks for its folders, jars and Java, from the server layout and
//! environment overrides (`SOULSHALE_FABRIC_*`, `SOULSHALE_JAVA`).
//!
//! Defaults for a plugin installed in `<server>/plugins/fabric/`:
//! - server folder: two levels above the plugin's data folder (the JVM's working directory);
//! - mods: `<server>/mods` (the folder Fabric Loader scans itself);
//! - runtime jars: `<server>/mods/.cache/fabric/runtime`;
//! - launcher and bridge jars: next to `plugin.toml` (`soulshale-fabric-launcher.jar`,
//!   `soulshale-fabric-bridge.jar`).

use std::path::{Path, PathBuf};

use soulshale_mods::Resolution;

/// Default largest JVM heap in MiB (the JVM starts with `-Xms16m -Xmx<heap>`).
pub const DEFAULT_HEAP_MB: u32 = 1024;
/// Java feature release mods are resolved against and the bridge is compiled for.
pub const DEFAULT_JAVA_VERSION: &str = "21";

/// Resolved paths and options of the Fabric layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Server folder: working directory of the Fabric JVM.
    pub server_root: PathBuf,
    /// The `mods/` folder Fabric Loader scans.
    pub mods_dir: PathBuf,
    /// Where the pinned runtime jars are kept.
    pub runtime_dir: PathBuf,
    /// Launcher jar (application class path).
    pub launcher_jar: PathBuf,
    /// Bridge jar (Knot's class path).
    pub bridge_jar: PathBuf,
    /// The `java` program.
    pub java: PathBuf,
    /// Java feature release for dependency resolution (`java >= 21`).
    pub java_feature_version: String,
    /// Largest JVM heap in MiB.
    pub heap_mb: u32,
    /// Allowed SHA-256 hashes of jars in `mods/` (empty: all allowed).
    pub pins: String,
    /// Mod ids that must be installed (and therefore be on clients that join) вЂ” checked against
    /// the resolved server mods.
    pub client_required: Vec<String>,
    /// Further JVM arguments.
    pub jvm_args: Vec<String>,
}

impl Settings {
    /// Reads the settings from the environment and the plugin's data folder.
    pub fn from_env() -> Result<Self, String> {
        let data = soulshale_plugin::data_dir().map_err(|e| format!("plugin data folder: {e}"))?;
        Self::from_lookup(&data, |name| {
            soulshale_platform::env::var(name)
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
    }

    /// [`Self::from_env`] with an explicit data folder and variable lookup (for tests).
    pub fn from_lookup(
        data_dir: &Path,
        get: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let derived_root = data_dir
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let mods_dir = get("SOULSHALE_FABRIC_MODS_DIR").map_or_else(
            || derived_root.as_ref().map(|root| root.join("mods")),
            |path| Some(PathBuf::from(path)),
        );
        let mods_dir = mods_dir.ok_or_else(|| {
            format!(
                "cannot derive the server folder from {} (set SOULSHALE_FABRIC_MODS_DIR)",
                data_dir.display()
            )
        })?;
        let server_root = get("SOULSHALE_FABRIC_SERVER_ROOT")
            .map(PathBuf::from)
            .or(derived_root)
            .or_else(|| mods_dir.parent().map(Path::to_path_buf))
            .ok_or("cannot derive the server folder (set SOULSHALE_FABRIC_SERVER_ROOT)")?;
        let runtime_dir = get("SOULSHALE_FABRIC_RUNTIME_DIR").map_or_else(
            || mods_dir.join(".cache").join("fabric").join("runtime"),
            PathBuf::from,
        );
        let launcher_jar = get("SOULSHALE_FABRIC_LAUNCHER_JAR").map_or_else(
            || data_dir.join("soulshale-fabric-launcher.jar"),
            PathBuf::from,
        );
        let bridge_jar = get("SOULSHALE_FABRIC_BRIDGE_JAR").map_or_else(
            || data_dir.join("soulshale-fabric-bridge.jar"),
            PathBuf::from,
        );
        let java = get("SOULSHALE_JAVA").map_or_else(|| PathBuf::from("java"), PathBuf::from);
        let java_feature_version =
            get("SOULSHALE_FABRIC_JAVA_VERSION").unwrap_or_else(|| DEFAULT_JAVA_VERSION.to_owned());
        let heap_mb = match get("SOULSHALE_FABRIC_HEAP_MB") {
            None => DEFAULT_HEAP_MB,
            Some(text) => {
                let parsed: u32 = text
                    .trim()
                    .parse()
                    .map_err(|_| format!("SOULSHALE_FABRIC_HEAP_MB: `{text}` is not a number"))?;
                if !(64..=65536).contains(&parsed) {
                    return Err(format!(
                        "SOULSHALE_FABRIC_HEAP_MB: {parsed} is outside 64..=65536 MiB"
                    ));
                }
                parsed
            }
        };
        let pins = get("SOULSHALE_FABRIC_PINS").unwrap_or_default();
        let client_required = get("SOULSHALE_FABRIC_CLIENT_REQUIRED")
            .map(|text| {
                text.split(',')
                    .map(|id| id.trim().to_ascii_lowercase())
                    .filter(|id| !id.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let jvm_args = get("SOULSHALE_FABRIC_JVM_ARGS")
            .map(|text| text.split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default();
        Ok(Self {
            server_root,
            mods_dir,
            runtime_dir,
            launcher_jar,
            bridge_jar,
            java,
            java_feature_version,
            heap_mb,
            pins,
            client_required,
            jvm_args,
        })
    }

    /// Checks that every mod listed in `client-required` is among the resolved server mods:
    /// a mod whose registries or packets clients must match has to be installed on both sides.
    pub fn check_client_required(&self, resolution: &Resolution) -> Result<(), String> {
        for required in &self.client_required {
            let present = resolution
                .mods
                .iter()
                .any(|m| m.metadata.id.eq_ignore_ascii_case(required));
            if !present {
                return Err(format!(
                    "SOULSHALE_FABRIC_CLIENT_REQUIRED lists `{required}`, but that mod is not among the server mods in {}; install it on the server too or remove it from the list",
                    self.mods_dir.display()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soulshale_mods::{BuiltinMods, ResolveOptions, resolve};

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn defaults_follow_the_server_layout() {
        let data = Path::new("/srv/server/plugins/fabric");
        let settings = Settings::from_lookup(data, env(&[])).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(settings.server_root, Path::new("/srv/server"));
        assert_eq!(settings.mods_dir, Path::new("/srv/server/mods"));
        assert_eq!(
            settings.runtime_dir,
            Path::new("/srv/server/mods/.cache/fabric/runtime")
        );
        assert_eq!(
            settings.launcher_jar,
            Path::new("/srv/server/plugins/fabric/soulshale-fabric-launcher.jar")
        );
        assert_eq!(
            settings.bridge_jar,
            Path::new("/srv/server/plugins/fabric/soulshale-fabric-bridge.jar")
        );
        assert_eq!(settings.java, Path::new("java"));
        assert_eq!(settings.heap_mb, DEFAULT_HEAP_MB);
        assert_eq!(settings.java_feature_version, "21");
    }

    #[test]
    fn overrides_and_validation() {
        let data = Path::new("/srv/server/plugins/fabric");
        let settings = Settings::from_lookup(
            data,
            env(&[
                ("SOULSHALE_JAVA", "/opt/jdk21/bin/java"),
                ("SOULSHALE_FABRIC_HEAP_MB", "2048"),
                ("SOULSHALE_FABRIC_PINS", "a=00,b=11"),
                ("SOULSHALE_FABRIC_CLIENT_REQUIRED", "Mod-A, mod-b"),
                (
                    "SOULSHALE_FABRIC_JVM_ARGS",
                    "-Dfabric.log.level=debug -Xss4m",
                ),
                ("SOULSHALE_FABRIC_MODS_DIR", "/data/mods"),
            ]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(settings.java, Path::new("/opt/jdk21/bin/java"));
        assert_eq!(settings.heap_mb, 2048);
        assert_eq!(settings.mods_dir, Path::new("/data/mods"));
        assert_eq!(settings.client_required, ["mod-a", "mod-b"]);
        assert_eq!(settings.jvm_args, ["-Dfabric.log.level=debug", "-Xss4m"]);
        assert!(Settings::from_lookup(data, env(&[("SOULSHALE_FABRIC_HEAP_MB", "8")])).is_err());
        assert!(Settings::from_lookup(data, env(&[("SOULSHALE_FABRIC_HEAP_MB", "big")])).is_err());
    }

    #[test]
    fn required_client_mods_must_be_loaded_on_the_server() {
        let dir = std::env::temp_dir().join(format!(
            "soulshale-fabric-layer-settings-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let resolution =
            resolve(&dir, &BuiltinMods::default(), &ResolveOptions::default()).unwrap();
        assert_eq!(resolution.mods.len(), 0);
        let data = Path::new("/srv/server/plugins/fabric");
        let ok = Settings::from_lookup(data, env(&[])).unwrap();
        assert!(ok.check_client_required(&resolution).is_ok());
        let missing = Settings::from_lookup(
            data,
            env(&[("SOULSHALE_FABRIC_CLIENT_REQUIRED", "missing-mod")]),
        )
        .unwrap();
        let error = missing.check_client_required(&resolution).unwrap_err();
        assert!(error.contains("missing-mod"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
