//! The pinned Fabric Loader runtime: the manifest in `java/fabric-bridge/runtime/fabric-runtime.toml`
//! (URLs and SHA-256 hashes) and its verified download into the server's cache directory.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use soulshale_platform::fs;
use std::io::Read as _;

use soulshale_platform::http::{Client, Config};

/// The pinned runtime manifest of this checkout.
pub const MANIFEST_TEXT: &str =
    include_str!("../../../java/fabric-bridge/runtime/fabric-runtime.toml");

/// Largest artifact accepted from Maven (32 MiB; the largest pinned jar is about 2 MiB).
const MAX_ARTIFACT_BYTES: u64 = 32 << 20;
/// Where the runtime lives below the server folder, next to (not inside) `mods/`.
pub const CACHE_DIR: &str = "mods/.cache/fabric/runtime";

/// One pinned jar of the runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    /// File name in the cache.
    pub name: String,
    /// Download URL.
    pub url: String,
    /// Expected SHA-256 (lower-case hex).
    pub sha256: String,
}

/// The pinned Fabric runtime of a Minecraft version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeManifest {
    /// Minecraft version the runtime is for (`1.21.1`).
    pub game: String,
    /// Fabric Loader version (`0.20.1`).
    pub loader: String,
    /// Protocol version of the game.
    pub protocol: u32,
    /// The jars of the runtime, in class path order.
    pub artifacts: Vec<Artifact>,
}

/// Parses the pinned runtime manifest.
pub fn manifest() -> Result<RuntimeManifest, String> {
    parse_manifest(MANIFEST_TEXT)
}

/// Parses a runtime manifest in the format of `fabric-runtime.toml`.
pub fn parse_manifest(text: &str) -> Result<RuntimeManifest, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("fabric runtime manifest: {e}"))?;
    let field = |key: &str| -> Result<String, String> {
        table
            .get(key)
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("fabric runtime manifest: `{key}` is missing"))
    };
    let game = field("game")?;
    let loader = field("loader")?;
    let protocol = table
        .get("protocol")
        .and_then(toml::Value::as_integer)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or("fabric runtime manifest: `protocol` is missing or not a number")?;
    let list = table
        .get("artifact")
        .and_then(toml::Value::as_array)
        .ok_or("fabric runtime manifest: no `[[artifact]]` entries")?;
    let mut artifacts = Vec::with_capacity(list.len());
    for entry in list {
        let name = string_field(entry, "name")?;
        let url = string_field(entry, "url")?;
        let sha256 = string_field(entry, "sha256")?.to_ascii_lowercase();
        if !url.starts_with("https://") {
            return Err(format!(
                "fabric runtime manifest: artifact `{name}` has a non-HTTPS URL"
            ));
        }
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!(
                "fabric runtime manifest: artifact `{name}` has an invalid SHA-256"
            ));
        }
        artifacts.push(Artifact { name, url, sha256 });
    }
    Ok(RuntimeManifest {
        game,
        loader,
        protocol,
        artifacts,
    })
}

fn string_field(value: &toml::Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("fabric runtime manifest: an artifact has no `{key}`"))
}

/// SHA-256 of a file as lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

fn http_client() -> Client {
    Client::new(&Config {
        connect: Some(Duration::from_secs(20)),
        send: Some(Duration::from_secs(30)),
        response: Some(Duration::from_secs(60)),
        per_read: Some(Duration::from_secs(60)),
        https_only: true,
        user_agent: Some("Soulshale-FabricLayer/0.1"),
        ..Config::default()
    })
}

fn download_verified(client: &Client, artifact: &Artifact, to: &Path) -> Result<(), String> {
    let response = client
        .get(&artifact.url)
        .call()
        .map_err(|e| format!("download {}: {e}", artifact.url))?;
    let status = response.status();
    if status != 200 {
        return Err(format!("download {}: HTTP {status}", artifact.url));
    }
    let bytes = response
        .read_to_vec(MAX_ARTIFACT_BYTES)
        .map_err(|e| format!("download {}: {e}", artifact.url))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    let mut actual = String::with_capacity(64);
    for byte in digest {
        let _ = write!(actual, "{byte:02x}");
    }
    if actual != artifact.sha256 {
        return Err(format!(
            "{}: SHA-256 mismatch (expected {}, got {actual})",
            artifact.url, artifact.sha256
        ));
    }
    let part = to.with_extension("part");
    fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
    fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(())
}

/// Makes sure `to` is the file at `url` with SHA-256 `sha256` (downloading it if missing or
/// altered). Used for the pinned runtime and for the pinned Fabric API module jars tests load.
pub fn ensure_pinned_file(
    url: &str,
    sha256: &str,
    to: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let artifact = Artifact {
        name: to
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("artifact")
            .to_owned(),
        url: url.to_owned(),
        sha256: sha256.to_ascii_lowercase(),
    };
    let client = http_client();
    ensure_artifact(&client, &artifact, to, progress)
}

fn ensure_artifact(
    client: &Client,
    artifact: &Artifact,
    path: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let valid = path
        .is_file()
        .then(|| sha256_file(path).ok())
        .flatten()
        .is_some_and(|sha| sha == artifact.sha256);
    if !valid {
        progress(&format!(
            "downloading {} ({})",
            artifact.name, artifact.url
        ));
        download_verified(client, artifact, path)?;
    }
    Ok(())
}

/// Makes sure every jar of `manifest` is in `dir` with its pinned SHA-256 (downloading the
/// missing or altered ones) and returns their paths in class path order.
pub fn ensure_runtime_in(
    dir: &Path,
    manifest: &RuntimeManifest,
    progress: &mut dyn FnMut(&str),
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let client = http_client();
    let mut paths = Vec::with_capacity(manifest.artifacts.len());
    for artifact in &manifest.artifacts {
        if artifact.name.contains('/')
            || artifact.name.contains('\\')
            || artifact.name.contains("..")
        {
            return Err(format!(
                "fabric runtime manifest: invalid artifact name `{}`",
                artifact.name
            ));
        }
        let path = dir.join(&artifact.name);
        ensure_artifact(&client, artifact, &path, progress)?;
        paths.push(path);
    }
    Ok(paths)
}

/// Parses a JSON value of a bridge reply as an object.
pub fn as_object(value: &Value) -> Result<&serde_json::Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| "bridge reply is not a JSON object".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_manifest_lists_loader_mixin_and_intermediary() {
        let manifest = manifest().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(manifest.game, "1.21.1");
        assert_eq!(manifest.loader, "0.20.1");
        assert_eq!(manifest.protocol, 767);
        let names: Vec<&str> = manifest.artifacts.iter().map(|a| a.name.as_str()).collect();
        assert!(names.iter().any(|n| n.starts_with("fabric-loader-")));
        assert!(names.iter().any(|n| n.starts_with("sponge-mixin-")));
        assert!(names.iter().any(|n| n.starts_with("intermediary-")));
        assert!(names.iter().any(|n| n.starts_with("asm-")));
        for artifact in &manifest.artifacts {
            assert!(
                artifact.url.starts_with("https://maven.fabricmc.net/")
                    || artifact.url.starts_with("https://repo1.maven.org/")
                    || artifact.url.starts_with("https://libraries.minecraft.net/"),
                "{}",
                artifact.url
            );
            assert_eq!(artifact.sha256.len(), 64);
        }
    }

    #[test]
    fn malformed_manifests_are_rejected() {
        assert!(parse_manifest("game = \"1.21.1\"").is_err());
        let bad_url =
            MANIFEST_TEXT.replace("https://maven.fabricmc.net/", "http://example.invalid/");
        assert!(parse_manifest(&bad_url).is_err());
        let bad_sha = MANIFEST_TEXT.replace(
            "d0c5a082e07410aaff9de7ab196aa6b4236002870f9ba3ad5c1260fcce5110ad",
            "zzzz",
        );
        assert!(parse_manifest(&bad_sha).is_err());
    }
}
