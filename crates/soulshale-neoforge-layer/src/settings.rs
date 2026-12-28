//! Where the NeoForge layer prototype looks for its folders, jars and Java, from the server
//! layout and environment overrides (`SOULSHALE_NEOFORGE_*`, `SOULSHALE_JAVA`).
//!
//! Defaults for a plugin installed in `<server>/plugins/neoforge/`:
//! - server folder: two levels above the plugin's data folder;
//! - mods: `<server>/mods`;
//! - mode: `host` (prototype sidecar JVM); `SOULSHALE_NEOFORGE_MODE=official` launches the
//!   official NeoForge 21.1.268 server instead;
//! - runtime jars: `<server>/mods/.cache/neoforge/runtime`;
//! - official install: `<server>/mods/.cache/neoforge/official`;
//! - installer cache: `<server>/mods/.cache/neoforge/installer`;
//! - host jar: `neoforge-host.jar` next to `plugin.toml`; when absent it is compiled into
//!   `<server>/mods/.cache/neoforge/`.

use std::path::{Path, PathBuf};

/// Which NeoForge backend the layer plugin runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The lightweight sidecar JVM (real FML discovery + `@Mod` construction and `EventBus`
    /// against the pinned FML/bus jars, no Minecraft classes).
    Host,
    /// The official NeoForge 21.1.268 server (official installer, patched Minecraft 1.21.1 and
    /// genuine ModLauncher/FML) running real mods from `mods/`.
    Official,
}

impl Mode {
    /// Parses `SOULSHALE_NEOFORGE_MODE` (`host` or `official`; empty means `host`).
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "host" | "prototype" => Ok(Self::Host),
            "official" | "server" => Ok(Self::Official),
            other => Err(format!(
                "SOULSHALE_NEOFORGE_MODE `{other}` is not `host` or `official`"
            )),
        }
    }

    /// The value as written in `SOULSHALE_NEOFORGE_MODE`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Official => "official",
        }
    }
}

/// Resolved paths of the NeoForge layer prototype.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Server folder: working directory of the JVM.
    pub server_root: PathBuf,
    /// The `mods/` folder scanned for `META-INF/neoforge.mods.toml`.
    pub mods_dir: PathBuf,
    /// Which backend runs the NeoForge mods.
    pub mode: Mode,
    /// Where the pinned NeoForge runtime jars are kept (host mode).
    pub runtime_dir: PathBuf,
    /// Where the official NeoForge server is installed and runs (official mode).
    pub official_dir: PathBuf,
    /// Where the pinned official NeoForge installer jar is downloaded.
    pub installer_dir: PathBuf,
    /// Port of the official NeoForge server (`SOULSHALE_NEOFORGE_PORT`, default 25565).
    pub official_port: u16,
    /// Heap of the official NeoForge server in MiB (`SOULSHALE_NEOFORGE_HEAP_MB`, default 2048).
    pub official_heap_mb: u32,
    /// Transfer players who join this server to the official NeoForge server
    /// (`SOULSHALE_NEOFORGE_TRANSFER`, default on in `official` mode, off in `host` mode).
    pub transfer: bool,
    /// Host players are transferred to (`SOULSHALE_NEOFORGE_TRANSFER_HOST`, default `127.0.0.1`).
    pub transfer_host: String,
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
        let mode = Mode::parse(&get("SOULSHALE_NEOFORGE_MODE").unwrap_or_default())?;
        let runtime_dir = get("SOULSHALE_NEOFORGE_RUNTIME_DIR").map_or_else(
            || mods_dir.join(".cache").join("neoforge").join("runtime"),
            PathBuf::from,
        );
        let cache_dir = mods_dir.join(".cache").join("neoforge");
        let official_dir = get("SOULSHALE_NEOFORGE_OFFICIAL_DIR")
            .map_or_else(|| cache_dir.join("official"), PathBuf::from);
        let installer_dir = get("SOULSHALE_NEOFORGE_INSTALLER_DIR")
            .map_or_else(|| cache_dir.join("installer"), PathBuf::from);
        let official_port = match get("SOULSHALE_NEOFORGE_PORT") {
            Some(value) => value
                .trim()
                .parse::<u16>()
                .map_err(|e| format!("SOULSHALE_NEOFORGE_PORT `{value}`: {e}"))?,
            None => 25565,
        };
        let official_heap_mb = match get("SOULSHALE_NEOFORGE_HEAP_MB") {
            Some(value) => value
                .trim()
                .parse::<u32>()
                .map_err(|e| format!("SOULSHALE_NEOFORGE_HEAP_MB `{value}`: {e}"))?,
            None => 2048,
        };
        let transfer = match get("SOULSHALE_NEOFORGE_TRANSFER") {
            Some(value) => parse_switch("SOULSHALE_NEOFORGE_TRANSFER", &value)?,
            None => mode == Mode::Official,
        };
        let transfer_host = get("SOULSHALE_NEOFORGE_TRANSFER_HOST")
            .map_or_else(|| "127.0.0.1".to_owned(), |value| value.trim().to_owned());
        let host_jar = get("SOULSHALE_NEOFORGE_HOST_JAR")
            .map_or_else(|| data_dir.join("neoforge-host.jar"), PathBuf::from);
        let java = get("SOULSHALE_JAVA").map_or_else(|| PathBuf::from("java"), PathBuf::from);
        Ok(Self {
            server_root,
            mods_dir,
            mode,
            runtime_dir,
            official_dir,
            installer_dir,
            official_port,
            official_heap_mb,
            transfer,
            transfer_host,
            host_jar,
            java,
        })
    }
}

/// Parses an on/off setting (`on`, `true`, `yes`, `1` / `off`, `false`, `no`, `0`).
fn parse_switch(name: &str, value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        other => Err(format!("{name} `{other}` is not `on` or `off`")),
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
        assert_eq!(settings.mode, Mode::Host);
        assert_eq!(
            settings.runtime_dir,
            Path::new("/srv/server/mods/.cache/neoforge/runtime")
        );
        assert_eq!(
            settings.official_dir,
            Path::new("/srv/server/mods/.cache/neoforge/official")
        );
        assert_eq!(
            settings.installer_dir,
            Path::new("/srv/server/mods/.cache/neoforge/installer")
        );
        assert_eq!(settings.official_port, 25565);
        assert_eq!(settings.official_heap_mb, 2048);
        assert!(!settings.transfer);
        assert_eq!(settings.transfer_host, "127.0.0.1");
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
                ("SOULSHALE_NEOFORGE_MODE", "official"),
                ("SOULSHALE_NEOFORGE_OFFICIAL_DIR", "/o"),
                ("SOULSHALE_NEOFORGE_INSTALLER_DIR", "/i"),
                ("SOULSHALE_NEOFORGE_PORT", "25599"),
                ("SOULSHALE_NEOFORGE_HEAP_MB", "1024"),
                ("SOULSHALE_NEOFORGE_TRANSFER", "on"),
                ("SOULSHALE_NEOFORGE_TRANSFER_HOST", "play.example.com"),
            ]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(settings.mods_dir, Path::new("/m/mods"));
        assert_eq!(settings.runtime_dir, Path::new("/r"));
        assert_eq!(settings.host_jar, Path::new("/h/host.jar"));
        assert_eq!(settings.java, Path::new("/jdk/bin/java"));
        assert_eq!(settings.server_root, Path::new("/srv/server"));
        assert_eq!(settings.mode, Mode::Official);
        assert_eq!(settings.official_dir, Path::new("/o"));
        assert_eq!(settings.installer_dir, Path::new("/i"));
        assert_eq!(settings.official_port, 25599);
        assert_eq!(settings.official_heap_mb, 1024);
        assert!(settings.transfer);
        assert_eq!(settings.transfer_host, "play.example.com");
    }

    #[test]
    fn official_mode_transfers_by_default_and_switches_can_be_disabled() {
        let data = Path::new("/srv/server/plugins/neoforge");
        let official = Settings::from_lookup(data, env(&[("SOULSHALE_NEOFORGE_MODE", "official")]))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(official.transfer);
        assert_eq!(official.transfer_host, "127.0.0.1");
        let off = Settings::from_lookup(
            data,
            env(&[
                ("SOULSHALE_NEOFORGE_MODE", "official"),
                ("SOULSHALE_NEOFORGE_TRANSFER", "off"),
            ]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(!off.transfer);
        assert!(
            Settings::from_lookup(data, env(&[("SOULSHALE_NEOFORGE_TRANSFER", "maybe")]),).is_err()
        );
    }

    #[test]
    fn modes_and_numbers_are_validated() {
        assert_eq!(Mode::parse("").unwrap_or(Mode::Host), Mode::Host);
        assert_eq!(Mode::parse(" HOST ").unwrap_or(Mode::Official), Mode::Host);
        assert_eq!(
            Mode::parse("official").unwrap_or(Mode::Host),
            Mode::Official
        );
        assert_eq!(Mode::Host.as_str(), "host");
        assert_eq!(Mode::Official.as_str(), "official");
        assert!(Mode::parse("something-else").is_err());
        let data = Path::new("/srv/server/plugins/neoforge");
        assert!(Settings::from_lookup(data, env(&[("SOULSHALE_NEOFORGE_MODE", "nope")]),).is_err());
        assert!(
            Settings::from_lookup(data, env(&[("SOULSHALE_NEOFORGE_PORT", "not-a-port")]),)
                .is_err()
        );
    }
}
