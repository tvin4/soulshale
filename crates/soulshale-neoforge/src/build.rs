//! Building the NeoForge prototype JVM host and its test mod from `java/neoforge-bridge` with
//! `javac` and the zip writer of this crate.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use soulshale_platform::env;
use soulshale_platform::fs;
use soulshale_platform::process::Command;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// The repository root (two levels above this crate).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// `java/neoforge-bridge` in the repository.
pub fn java_dir() -> PathBuf {
    repo_root().join("java").join("neoforge-bridge")
}

/// A JDK tool such as `javac`: `$SOULSHALE_JAVA_HOME/bin`, else `$JAVA_HOME/bin`, else `PATH`.
pub fn find_jdk_tool(tool: &str) -> PathBuf {
    let exe = if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_owned()
    };
    for variable in ["SOULSHALE_JAVA_HOME", "JAVA_HOME"] {
        if let Some(home) = env::var_os(variable) {
            let candidate = PathBuf::from(home).join("bin").join(&exe);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from(exe)
}

/// The java runtime of a JDK (`$SOULSHALE_JAVA_HOME/bin/java`, else `$JAVA_HOME/bin/java`).
pub fn find_java() -> PathBuf {
    find_jdk_tool("java")
}

fn path_separator() -> &'static str {
    if cfg!(windows) { ";" } else { ":" }
}

fn class_path(entries: &[PathBuf]) -> String {
    entries
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(path_separator())
}

fn list_files(dir: &Path, extension: Option<&str>, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            list_files(&path, extension, out)?;
        } else if extension.is_none_or(|ext| path.extension().is_some_and(|e| e == ext)) {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

fn compile(
    javac: &Path,
    out_dir: &Path,
    class_path: &str,
    sources: &[PathBuf],
) -> Result<(), String> {
    if sources.is_empty() {
        return Err("no Java sources to compile".into());
    }
    fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut args: Vec<OsString> = vec![
        "-proc:none".into(),
        "--release".into(),
        "21".into(),
        "-encoding".into(),
        "UTF-8".into(),
        "-g".into(),
        "-nowarn".into(),
        "-d".into(),
        out_dir.as_os_str().to_owned(),
    ];
    if !class_path.is_empty() {
        args.push("-cp".into());
        args.push(class_path.into());
    }
    args.extend(sources.iter().map(|p| p.as_os_str().to_owned()));
    let output = Command::new(javac).args(&args).output().map_err(|e| {
        format!(
            "cannot run `{}`: {e} (set JAVA_HOME or SOULSHALE_JAVA_HOME to a JDK 21 or newer)",
            javac.display()
        )
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "javac failed ({}):\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    ))
}

fn clean_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

fn collect_tree(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .map(|e| {
            e.map(|e| e.path())
                .map_err(|e| format!("{}: {e}", dir.display()))
        })
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_tree(&path, base, out)?;
        } else {
            let relative = path
                .strip_prefix(base)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let name = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            out.push((name, bytes));
        }
    }
    Ok(())
}

/// Writes a jar from (entry name, bytes) pairs, sorted by name for reproducible builds.
pub fn write_jar(jar: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    if let Some(parent) = jar.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let file = fs::File::create(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    for (name, bytes) in sorted {
        writer
            .start_file(name.as_str(), options)
            .map_err(|e| format!("{}: {name}: {e}", jar.display()))?;
        writer
            .write_all(bytes)
            .map_err(|e| format!("{}: {name}: {e}", jar.display()))?;
    }
    writer
        .finish()
        .map_err(|e| format!("{}: {e}", jar.display()))?;
    Ok(())
}

/// Compiles the NeoForge prototype host from `java/neoforge-bridge/src` into
/// `out_dir/neoforge-host.jar`.
pub fn build_host(out_dir: &Path, runtime_jars: &[PathBuf]) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let source = java_dir().join("src");
    let classes = out_dir.join("neoforge-host-classes");
    clean_dir(&classes)?;
    let mut sources = Vec::new();
    list_files(&source, Some("java"), &mut sources)?;
    compile(&javac, &classes, &class_path(runtime_jars), &sources)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    let jar = out_dir.join("neoforge-host.jar");
    write_jar(&jar, &files)?;
    Ok(jar)
}

/// Compiles the NeoForge test mod from `java/neoforge-bridge/testmods/neoforge-test` against the
/// runtime and host jars into `out_dir/soulshale-neoforge-test-1.0.0.jar`.
pub fn build_test_mod(
    out_dir: &Path,
    runtime_jars: &[PathBuf],
    host_jar: &Path,
) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let testmod = java_dir().join("testmods").join("neoforge-test");
    let mut cp = runtime_jars.to_vec();
    cp.push(host_jar.to_path_buf());
    let classes = out_dir.join("neoforge-test-classes");
    clean_dir(&classes)?;
    let mut sources = Vec::new();
    list_files(&testmod.join("src"), Some("java"), &mut sources)?;
    compile(&javac, &classes, &class_path(&cp), &sources)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    let descriptor = testmod.join("META-INF").join("neoforge.mods.toml");
    let bytes = fs::read(&descriptor).map_err(|e| format!("{}: {e}", descriptor.display()))?;
    files.push(("META-INF/neoforge.mods.toml".to_owned(), bytes));
    let jar = out_dir.join("soulshale-neoforge-test-1.0.0.jar");
    write_jar(&jar, &files)?;
    Ok(jar)
}

/// Compiles the minimal Mojang-named `minecraft` module (`module-info.java` and
/// `net.minecraft.server.Main`) used by the bounded FML launch prototype.
pub fn build_fml_game_jar(out_dir: &Path) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let source = java_dir().join("fml-probe").join("src").join("minecraft");
    let classes = out_dir.join("fml-minecraft-classes");
    clean_dir(&classes)?;
    let mut sources = Vec::new();
    list_files(&source, Some("java"), &mut sources)?;
    compile(&javac, &classes, "", &sources)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    files.push((
        "META-INF/MANIFEST.MF".to_owned(),
        b"Manifest-Version: 1.0\r\n\r\n".to_vec(),
    ));
    let jar = out_dir.join("minecraft-1.21.1-probe.jar");
    write_jar(&jar, &files)?;
    Ok(jar)
}

/// Compiles the minimal built-in `neoforge` stub mod (mod descriptor, `@Mod` class and the
/// `NoVizFallback` class FML's no-window provider asks for) for the FML launch prototype.
pub fn build_fml_neoforge_stub_jar(
    out_dir: &Path,
    runtime_jars: &[PathBuf],
) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let stub = java_dir().join("fml-probe").join("neoforge-stub");
    let classes = out_dir.join("fml-neoforge-stub-classes");
    clean_dir(&classes)?;
    let mut sources = Vec::new();
    list_files(&stub.join("src"), Some("java"), &mut sources)?;
    compile(&javac, &classes, &class_path(runtime_jars), &sources)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    let descriptor = stub.join("META-INF").join("neoforge.mods.toml");
    let bytes = fs::read(&descriptor).map_err(|e| format!("{}: {e}", descriptor.display()))?;
    files.push(("META-INF/neoforge.mods.toml".to_owned(), bytes));
    let jar = out_dir.join("neoforge-21.1.268-universal-probe.jar");
    write_jar(&jar, &files)?;
    Ok(jar)
}

/// Compiles the Soulshale companion mod for the official NeoForge backend from
/// `java/neoforge-bridge/official-bridge` against the official install's libraries into
/// `out_dir/soulshale-bridge-1.0.0.jar`. The mod only uses NeoForge/vanilla APIs: it exports
/// registered names and a world block snapshot for Soulshale's plugin.
pub fn build_official_bridge_jar(out_dir: &Path, classpath: &[PathBuf]) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let bridge = java_dir().join("official-bridge");
    let classes = out_dir.join("official-bridge-classes");
    clean_dir(&classes)?;
    let mut sources = Vec::new();
    list_files(&bridge.join("src"), Some("java"), &mut sources)?;
    compile(&javac, &classes, &class_path(classpath), &sources)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    let descriptor = bridge.join("META-INF").join("neoforge.mods.toml");
    let bytes = fs::read(&descriptor).map_err(|e| format!("{}: {e}", descriptor.display()))?;
    files.push(("META-INF/neoforge.mods.toml".to_owned(), bytes));
    let jar = out_dir.join("soulshale-bridge-1.0.0.jar");
    write_jar(&jar, &files)?;
    Ok(jar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_java_source_tree_exists() {
        let dir = java_dir();
        assert!(
            dir.join("src/dev/soulshale/neoforge/host/NeoForgeHost.java")
                .is_file()
        );
        assert!(dir.join("runtime/neoforge-runtime.toml").is_file());
        assert!(
            dir.join("testmods/neoforge-test/META-INF/neoforge.mods.toml")
                .is_file()
        );
    }

    #[test]
    fn the_fml_probe_source_tree_exists() {
        let probe = java_dir().join("fml-probe");
        assert!(probe.join("src/minecraft/module-info.java").is_file());
        assert!(
            probe
                .join("src/minecraft/net/minecraft/server/Main.java")
                .is_file()
        );
        assert!(
            probe
                .join("neoforge-stub/META-INF/neoforge.mods.toml")
                .is_file()
        );
    }

    #[test]
    fn the_official_bridge_mod_source_tree_exists() {
        let bridge = java_dir().join("official-bridge");
        assert!(bridge.join("META-INF/neoforge.mods.toml").is_file());
        assert!(
            bridge
                .join("src/dev/soulshale/officialbridge/OfficialBridgeMod.java")
                .is_file()
        );
    }
}
