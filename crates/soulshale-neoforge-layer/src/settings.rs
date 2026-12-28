//! Where the NeoForge layer prototype looks for its folders, jars and Java, from the server
//! layout and environment overrides (`SOULSHALE_NEOFORGE_*`, `SOULSHALE_JAVA`).
//!
//! Defaults for a plugin installed in `<server>/plugins/neoforge/`:
//! - server folder: two levels above the plugin's data folder;
//! - mods: `<server>/mods`;
//! - runtime jars: `<server>/mods/.cache/neoforge/runtime`;
//! - host jar: `neoforge-host.jar` next to `plugin.toml`; when absent it is compiled into
//!   `<server>/mods/.cache/neoforge/`.

use std::path::{Path, PathBuf};

/// Resolved paths of the NeoForge layer prototype.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Server folder: working directory of the JVM.
    pub server_root: PathBuf,
    /// The `mods/` folder scanned for `META-INF/neoforge.mods.toml`.
    pub mods_dir: PathBuf,
    /// Where the pinned NeoForge runtime jars are kept.
    pub runtime_dir: PathBuf,
    /// The optional prebuilt host jar (next to `plugin.toml`).
    pub host_jar: PathBuf,
    /// The `java` program.
    pub java: PathBuf,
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
        let mods_dir = get("SOULSHALE_NEOFORGE_MODS_DIR").map_or_else(
            || derived_root.as_ref().map(|root| root.join("mods")),
            |path| Some(PathBuf::from(path)),
        );
        let mods_dir = mods_dir.ok_or_else(|| {
            format!(
                "cannot derive the server folder from {} (set SOULSHALE_NEOFORGE_MODS_DIR)",
                data_dir.display()
            )
        })?;
        let server_root = get("SOULSHALE_NEOFORGE_SERVER_ROOT")
            .map(PathBuf::from)
            .or(derived_root)
            .or_else(|| mods_dir.parent().map(Path::to_path_buf))
            .ok_or("cannot derive the server folder (set SOULSHALE_NEOFORGE_SERVER_ROOT)")?;
        let runtime_dir = get("SOULSHALE_NEOFORGE_RUNTIME_DIR").map_or_else(
            || mods_dir.join(".cache").join("neoforge").join("runtime"),
            PathBuf::from,
        );
        let host_jar = get("SOULSHALE_NEOFORGE_HOST_JAR")
            .map_or_else(|| data_dir.join("neoforge-host.jar"), PathBuf::from);
        let java = get("SOULSHALE_JAVA").map_or_else(|| PathBuf::from("java"), PathBuf::from);
        Ok(Self {
            server_root,
            mods_dir,
            runtime_dir,
            host_jar,
            java,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let data = Path::new("/srv/server/plugins/neoforge");
        let settings = Settings::from_lookup(data, env(&[])).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(settings.server_root, Path::new("/srv/server"));
        assert_eq!(settings.mods_dir, Path::new("/srv/server/mods"));
        assert_eq!(
            settings.runtime_dir,
            Path::new("/srv/server/mods/.cache/neoforge/runtime")
        );
        assert_eq!(
            settings.host_jar,
            Path::new("/srv/server/plugins/neoforge/neoforge-host.jar")
        );
        assert_eq!(settings.java, Path::new("java"));
    }

    #[test]
    fn environment_overrides_are_read() {
        let data = Path::new("/srv/server/plugins/neoforge");
        let settings = Settings::from_lookup(
            data,
            env(&[
                ("SOULSHALE_NEOFORGE_MODS_DIR", "/m/mods"),
                ("SOULSHALE_NEOFORGE_RUNTIME_DIR", "/r"),
                ("SOULSHALE_NEOFORGE_HOST_JAR", "/h/host.jar"),
                ("SOULSHALE_JAVA", "/jdk/bin/java"),
            ]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(settings.mods_dir, Path::new("/m/mods"));
        assert_eq!(settings.runtime_dir, Path::new("/r"));
        assert_eq!(settings.host_jar, Path::new("/h/host.jar"));
        assert_eq!(settings.java, Path::new("/jdk/bin/java"));
        assert_eq!(settings.server_root, Path::new("/srv/server"));
    }
}
