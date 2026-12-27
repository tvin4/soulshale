//! Building the Java side of the Fabric layer from `java/fabric-bridge` with `javac` and the zip
//! writer of this crate (no Gradle or Maven needed): the launcher jar (application class path),
//! the bridge jar (Knot's, transformable class path) and the test mod jars.

use std::ffi::OsString;
use std::io::{Read as _, Write as _};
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

/// `java/fabric-bridge` in the repository.
pub fn java_dir() -> PathBuf {
    repo_root().join("java").join("fabric-bridge")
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

/// The class path separator of the platform.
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

/// The jars built from `java/fabric-bridge`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltJava {
    /// Launcher jar: `LoaderMain`, `ProtocolOut`, `SoulshaleGameProvider` and the game provider
    /// service file (application class path).
    pub launcher_jar: PathBuf,
    /// Bridge jar: host, protocol, mod API and game-side classes (Knot's class path).
    pub bridge_jar: PathBuf,
}

/// The test mod jars built from `java/fabric-bridge/testmods`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestMods {
    /// The outer test mod jar (goes into `mods/`); it embeds the nested mod jar.
    pub outer_jar: PathBuf,
    /// The nested test mod jar (inside `outer_jar` at `META-INF/jars/`).
    pub nested_jar: PathBuf,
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

fn run_javac(javac: &Path, args: &[OsString]) -> Result<(), String> {
    let output = Command::new(javac).args(args).output().map_err(|e| {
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
    run_javac(javac, &args)
}

fn clean_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

/// Collects the files below `dir` as (relative path with `/`, bytes), sorted by path.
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

fn jar_directory(classes: &Path, resources: Option<&Path>, jar: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    collect_tree(classes, classes, &mut files)?;
    if let Some(resources) = resources
        && resources.is_dir()
    {
        collect_tree(resources, resources, &mut files)?;
    }
    // Resources win over same-named class files (there are none in practice).
    let mut by_name: std::collections::BTreeMap<String, Vec<u8>> =
        std::collections::BTreeMap::new();
    for (name, bytes) in files {
        by_name.insert(name, bytes);
    }
    let files: Vec<(String, Vec<u8>)> = by_name.into_iter().collect();
    write_jar(jar, &files)
}

/// Compiles the launcher and bridge jars into `out_dir` against `runtime_jars` (Fabric Loader
/// and its libraries from [`crate::runtime::ensure_runtime`]).
pub fn build_layer(out_dir: &Path, runtime_jars: &[PathBuf]) -> Result<BuiltJava, String> {
    let javac = find_jdk_tool("javac");
    let source = java_dir();
    let src_root = source.join("src");
    let launcher_src = src_root
        .join("dev")
        .join("soulshale")
        .join("fabric")
        .join("launch");
    let launcher_classes = out_dir.join("launcher-classes");
    let bridge_classes = out_dir.join("bridge-classes");
    clean_dir(&launcher_classes)?;
    clean_dir(&bridge_classes)?;

    let mut launcher_sources = Vec::new();
    list_files(&launcher_src, Some("java"), &mut launcher_sources)?;
    let runtime_cp = class_path(runtime_jars);
    compile(&javac, &launcher_classes, &runtime_cp, &launcher_sources)?;

    let mut bridge_sources = Vec::new();
    list_files(&src_root, Some("java"), &mut bridge_sources)?;
    bridge_sources.retain(|path| !path.starts_with(&launcher_src));
    let mut bridge_cp_entries = runtime_jars.to_vec();
    bridge_cp_entries.push(launcher_classes.clone());
    compile(
        &javac,
        &bridge_classes,
        &class_path(&bridge_cp_entries),
        &bridge_sources,
    )?;

    let launcher_jar = out_dir.join("soulshale-fabric-launcher.jar");
    let bridge_jar = out_dir.join("soulshale-fabric-bridge.jar");
    jar_directory(
        &launcher_classes,
        Some(&source.join("resources")),
        &launcher_jar,
    )?;
    jar_directory(&bridge_classes, None, &bridge_jar)?;
    Ok(BuiltJava {
        launcher_jar,
        bridge_jar,
    })
}

fn compile_test_mod(
    javac: &Path,
    src: &Path,
    classes: &Path,
    class_path: &str,
) -> Result<(), String> {
    clean_dir(classes)?;
    let mut sources = Vec::new();
    list_files(src, Some("java"), &mut sources)?;
    compile(javac, classes, class_path, &sources)
}

/// Compiles the test mods (the bridge test mod with its Mixin and the nested test mod) into
/// `out_dir` against the built bridge jar and the runtime jars.
pub fn build_test_mods(
    out_dir: &Path,
    runtime_jars: &[PathBuf],
    layer: &BuiltJava,
) -> Result<TestMods, String> {
    let javac = find_jdk_tool("javac");
    let testmods = java_dir().join("testmods");
    let mut cp_entries = runtime_jars.to_vec();
    cp_entries.push(layer.bridge_jar.clone());
    let cp = class_path(&cp_entries);

    // The nested mod: sources, its fabric.mod.json at the root, packed into a jar.
    let nested_src = testmods.join("nested-test").join("src");
    let nested_classes = out_dir.join("nested-test-classes");
    compile_test_mod(&javac, &nested_src, &nested_classes, &cp)?;
    let nested_jar = out_dir.join("soulshale-nested-test-1.0.0.jar");
    jar_directory(
        &nested_classes,
        Some(&testmods.join("nested-test")),
        &nested_jar,
    )?;

    // The outer mod: sources, its resources and the nested jar under META-INF/jars/.
    let outer_src = testmods.join("bridge-test").join("src");
    let outer_classes = out_dir.join("bridge-test-classes");
    compile_test_mod(&javac, &outer_src, &outer_classes, &cp)?;
    let mut files = Vec::new();
    collect_tree(&outer_classes, &outer_classes, &mut files)?;
    let outer_resources = testmods.join("bridge-test");
    for name in ["fabric.mod.json", "soulshale_bridge_test.mixins.json"] {
        let path = outer_resources.join(name);
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        files.push((name.to_owned(), bytes));
    }
    let nested_bytes =
        fs::read(&nested_jar).map_err(|e| format!("{}: {e}", nested_jar.display()))?;
    files.push((
        "META-INF/jars/soulshale-nested-test-1.0.0.jar".to_owned(),
        nested_bytes,
    ));
    let outer_jar = out_dir.join("soulshale-bridge-test-1.0.0.jar");
    write_jar(&outer_jar, &files)?;
    Ok(TestMods {
        outer_jar,
        nested_jar,
    })
}

/// Extracts one entry of a jar (for example the Fabric API base module nested in the Fabric
/// API umbrella jar) to `to`.
pub fn extract_jar_entry(jar: &Path, entry: &str, to: &Path) -> Result<(), String> {
    let bytes = fs::read(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("{}: {e}", jar.display()))?;
    let mut file = archive
        .by_name(entry)
        .map_err(|e| format!("{}: {entry}: {e}", jar.display()))?;
    let mut out = Vec::new();
    file.read_to_end(&mut out)
        .map_err(|e| format!("{}: {entry}: {e}", jar.display()))?;
    fs::write(to, &out).map_err(|e| format!("{}: {e}", to.display()))
}

/// Compiles the Fabric API base test mod (a real Fabric mod using the published Fabric API
/// `EventFactory` from `fabric-api-base`) against the bridge jar and `fabric_api_mod`.
pub fn build_fabric_api_test_mod(
    out_dir: &Path,
    runtime_jars: &[PathBuf],
    layer: &BuiltJava,
    fabric_api_jars: &[PathBuf],
) -> Result<PathBuf, String> {
    let javac = find_jdk_tool("javac");
    let testmod = java_dir().join("testmods").join("fabric-api-test");
    let mut cp_entries = runtime_jars.to_vec();
    cp_entries.push(layer.bridge_jar.clone());
    cp_entries.extend(fabric_api_jars.iter().cloned());
    let cp = class_path(&cp_entries);
    let classes = out_dir.join("fabric-api-test-classes");
    compile_test_mod(&javac, &testmod.join("src"), &classes, &cp)?;
    let mut files = Vec::new();
    collect_tree(&classes, &classes, &mut files)?;
    let resources = testmod.join("fabric.mod.json");
    let bytes = fs::read(&resources).map_err(|e| format!("{}: {e}", resources.display()))?;
    files.push(("fabric.mod.json".to_owned(), bytes));
    let jar = out_dir.join("soulshale-fabric-api-test-1.0.0.jar");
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
            dir.join("src/dev/soulshale/fabric/launch/LoaderMain.java")
                .is_file()
        );
        assert!(
            dir.join("src/dev/soulshale/fabric/host/FabricHost.java")
                .is_file()
        );
        assert!(
            dir.join("resources/META-INF/services/net.fabricmc.loader.impl.game.GameProvider")
                .is_file()
        );
        assert!(dir.join("runtime/fabric-runtime.toml").is_file());
        assert!(dir.join("testmods/bridge-test/fabric.mod.json").is_file());
    }
}
