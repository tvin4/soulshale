//! Reading mod jars: what kind of jar it is (Fabric, NeoForge, Forge, Bukkit/Paper or unknown),
//! its `fabric.mod.json`, and nested jars (Jar-in-Jar) with bounded sizes. `Jar-in-Jar` nests jars
//! inside jars, up to [`MAX_NESTING_DEPTH`] levels.

use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest as _, Sha256};
use soulshale_platform::fs;
use zip::ZipArchive;

use crate::metadata::FabricMetadata;

/// Where `fabric.mod.json` lives at the root of a Fabric mod jar.
pub const FABRIC_METADATA: &str = "fabric.mod.json";
/// Largest `fabric.mod.json` read (1 MiB).
pub const MAX_METADATA_BYTES: u64 = 1 << 20;
/// Largest nested jar read (64 MiB).
pub const MAX_NESTED_JAR_BYTES: u64 = 64 << 20;
/// How deep nested jars may nest.
pub const MAX_NESTING_DEPTH: usize = 4;

/// The ecosystem a jar belongs to, from the descriptor files it contains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JarKind {
    /// Has `fabric.mod.json`.
    Fabric,
    /// Has `META-INF/neoforge.mods.toml`.
    NeoForge,
    /// Has `META-INF/mods.toml` (the older Forge descriptor).
    Forge,
    /// Has `plugin.yml` or `paper-plugin.yml` (loaded by the Open Bukkit Layer, not here).
    Bukkit,
    /// None of the known descriptors.
    Unknown,
}

impl JarKind {
    /// A short name for messages.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Fabric => "Fabric",
            Self::NeoForge => "NeoForge",
            Self::Forge => "Forge",
            Self::Bukkit => "Bukkit/Paper",
            Self::Unknown => "unknown",
        }
    }
}

/// Classifies a jar by its entry names. `fabric.mod.json` wins; otherwise the NeoForge, Forge
/// and Bukkit/Paper descriptors (`META-INF/neoforge.mods.toml`, `META-INF/mods.toml`,
/// `plugin.yml`, `paper-plugin.yml`) are checked in that order.
pub fn classify<S: AsRef<str>>(entries: &[S]) -> JarKind {
    let has = |wanted: &str| entries.iter().any(|e| e.as_ref() == wanted);
    if has(FABRIC_METADATA) {
        JarKind::Fabric
    } else if has("META-INF/neoforge.mods.toml") {
        JarKind::NeoForge
    } else if has("META-INF/mods.toml") {
        JarKind::Forge
    } else if has("paper-plugin.yml") || has("plugin.yml") {
        JarKind::Bukkit
    } else {
        JarKind::Unknown
    }
}

/// What a jar's descriptor says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedJar {
    /// The ecosystem of the jar.
    pub kind: JarKind,
    /// The parsed metadata of a Fabric jar, when valid.
    pub metadata: Option<FabricMetadata>,
    /// Why the `fabric.mod.json` of a Fabric jar is invalid.
    pub metadata_error: Option<String>,
}

/// A jar read from disk or from a nested entry: descriptor, size and SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadJar {
    /// The descriptor facts.
    pub parsed: ParsedJar,
    /// Size of the jar file in bytes.
    pub size: u64,
    /// SHA-256 of the jar bytes, lower-case hex.
    pub sha256: String,
}

/// The SHA-256 of `bytes` as lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing into a String cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn sha256_reader(reader: &mut impl std::io::Read) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|e| format!("read: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Reads the descriptor facts from an open archive.
pub fn parse_archive<R: Read + Seek>(mut archive: ZipArchive<R>) -> Result<ParsedJar, String> {
    let mut names = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|e| format!("unreadable jar entry {index}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("unreadable jar entry {index}: {e}"))?
            .into_owned();
        names.push(name);
    }
    let kind = classify(&names);
    if kind != JarKind::Fabric {
        return Ok(ParsedJar {
            kind,
            metadata: None,
            metadata_error: None,
        });
    }
    let mut entry = archive
        .by_name(FABRIC_METADATA)
        .map_err(|e| format!("{FABRIC_METADATA}: {e}"))?;
    if entry.size() > MAX_METADATA_BYTES {
        return Ok(ParsedJar {
            kind,
            metadata: None,
            metadata_error: Some(format!(
                "{FABRIC_METADATA} is larger than {MAX_METADATA_BYTES} bytes"
            )),
        });
    }
    let mut text = String::new();
    entry
        .by_ref()
        .take(MAX_METADATA_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("{FABRIC_METADATA}: {e}"))?;
    if text.len() as u64 > MAX_METADATA_BYTES {
        return Ok(ParsedJar {
            kind,
            metadata: None,
            metadata_error: Some(format!(
                "{FABRIC_METADATA} is larger than {MAX_METADATA_BYTES} bytes"
            )),
        });
    }
    Ok(match FabricMetadata::parse(&text) {
        Ok(metadata) => ParsedJar {
            kind,
            metadata: Some(metadata),
            metadata_error: None,
        },
        Err(error) => ParsedJar {
            kind,
            metadata: None,
            metadata_error: Some(error),
        },
    })
}

/// Reads a jar file from disk.
pub fn read_file(path: &Path) -> Result<ReadJar, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{}: not a file", path.display()));
    }
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sha256 = sha256_reader(&mut file).map_err(|e| format!("{}: {e}", path.display()))?;
    file.seek(SeekFrom::Start(0))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let archive = ZipArchive::new(file)
        .map_err(|e| format!("{}: not a readable jar: {e}", path.display()))?;
    let parsed = parse_archive(archive).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(ReadJar {
        parsed,
        size: metadata.len(),
        sha256,
    })
}

/// Reads a UTF-8 text entry (for example a NeoForge descriptor) of a jar file, refusing entries
/// larger than `limit` bytes.
pub fn read_text_entry(path: &Path, name: &str, limit: u64) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("{}: not a readable jar: {e}", path.display()))?;
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("{name}: not in the jar"))?;
    if entry.size() > limit {
        return Err(format!("{name} is larger than {limit} bytes"));
    }
    let mut text = String::new();
    entry
        .take(limit + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("{name}: {e}"))?;
    if text.len() as u64 > limit {
        return Err(format!("{name} is larger than {limit} bytes"));
    }
    Ok(text)
}

/// Picks the entry `name` out of an open archive, refusing anything over `limit` bytes.
fn read_entry<R: Read + Seek>(reader: R, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut archive = ZipArchive::new(reader).map_err(|e| format!("not a readable jar: {e}"))?;
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("missing nested jar `{name}`"))?;
    let mut bytes = Vec::new();
    entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("nested jar `{name}`: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("nested jar `{name}` is larger than {limit} bytes"));
    }
    Ok(bytes)
}

/// Reads a nested jar by its chain of entries: `chain[0]` inside the outer jar file, `chain[1]`
/// inside that jar, and so on. The chain must not be empty or deeper than [`MAX_NESTING_DEPTH`].
pub fn read_nested(outer: &Path, chain: &[String]) -> Result<ReadJar, String> {
    let Some(first) = chain.first() else {
        return Err("empty nested jar chain".into());
    };
    if chain.len() > MAX_NESTING_DEPTH {
        return Err(format!(
            "nested jars deeper than {MAX_NESTING_DEPTH} levels are not supported"
        ));
    }
    let file = fs::File::open(outer).map_err(|e| format!("{}: {e}", outer.display()))?;
    let mut bytes = read_entry(file, first, MAX_NESTED_JAR_BYTES)
        .map_err(|e| format!("{}: {e}", outer.display()))?;
    for name in &chain[1..] {
        bytes = read_entry(Cursor::new(bytes), name, MAX_NESTED_JAR_BYTES)?;
    }
    let sha256 = sha256_hex(&bytes);
    let size = bytes.len() as u64;
    let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| {
        format!(
            "nested jar `{}`: not a readable jar: {e}",
            chain.join(" -> ")
        )
    })?;
    let parsed = parse_archive(archive)?;
    Ok(ReadJar {
        parsed,
        size,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn classification_prefers_the_specific_ecosystem() {
        assert_eq!(
            classify(&entries(&["fabric.mod.json", "plugin.yml"])),
            JarKind::Fabric
        );
        assert_eq!(
            classify(&entries(&["META-INF/neoforge.mods.toml"])),
            JarKind::NeoForge
        );
        assert_eq!(classify(&entries(&["META-INF/mods.toml"])), JarKind::Forge);
        assert_eq!(classify(&entries(&["paper-plugin.yml"])), JarKind::Bukkit);
        assert_eq!(classify(&entries(&["plugin.yml"])), JarKind::Bukkit);
        assert_eq!(
            classify(&entries(&["META-INF/MANIFEST.MF"])),
            JarKind::Unknown
        );
    }

    #[test]
    fn hashes_are_lower_case_hex() {
        let sha = sha256_hex(b"abc");
        assert_eq!(
            sha,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
