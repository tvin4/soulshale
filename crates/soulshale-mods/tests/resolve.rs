//! Resolution tests against real jar archives built in temporary `mods/` directories.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use soulshale_mods::jar::sha256_hex;
use soulshale_mods::{BuiltinMods, Environment, ModSource, ResolveOptions, parse_pins, resolve};

static NEXT: AtomicU32 = AtomicU32::new(1);

struct TempMods {
    dir: PathBuf,
}

impl TempMods {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "soulshale-mods-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        Self { dir }
    }

    fn mods(&self) -> PathBuf {
        self.dir.join("mods")
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.mods().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for TempMods {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A `fabric.mod.json`: id, version and extra fields appended to the object.
fn meta(id: &str, version: &str, extra: &str) -> String {
    let extra = if extra.trim().is_empty() {
        String::new()
    } else {
        format!(",{extra}")
    };
    format!(r#"{{"schemaVersion":1,"id":"{id}","version":"{version}"{extra}}}"#)
}

fn mod_jar(id: &str, version: &str, extra: &str) -> Vec<u8> {
    zip(&[("fabric.mod.json", meta(id, version, extra).as_bytes())])
}

fn ids(resolution: &soulshale_mods::Resolution) -> Vec<&str> {
    resolution
        .mods
        .iter()
        .map(|m| m.metadata.id.as_str())
        .collect()
}

fn builtins() -> BuiltinMods {
    BuiltinMods::default()
}

#[test]
fn absent_mods_directory_has_no_mods() {
    let dir = TempMods::new();
    let resolution = resolve(
        &dir.dir.join("missing"),
        &builtins(),
        &ResolveOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(resolution.mods.len(), 0);
}

#[test]
fn single_mod_is_resolved_with_fabric_defaults() {
    let dir = TempMods::new();
    dir.write("simple-1.0.0.jar", &mod_jar("simple-mod", "1.0.0", ""));
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution), ["simple-mod"]);
    let m = &resolution.mods[0];
    assert_eq!(m.metadata.name, "simple-mod");
    assert_eq!(m.metadata.environment, Environment::Universal);
    assert!(matches!(m.source, ModSource::File(_)));
    assert_eq!(resolution.skipped.len(), 0);
}

#[test]
fn nested_jars_are_mods_and_dependencies_order_the_load() {
    let dir = TempMods::new();
    let nested = mod_jar(
        "inner-lib",
        "2.0.0",
        r#""entrypoints":{"main":["inner.Main"]}"#,
    );
    let outer = zip(&[
        (
            "fabric.mod.json",
            meta(
                "outer-mod",
                "1.0.0",
                r#""jars":[{"file":"META-INF/jars/inner.jar"}],"depends":{"inner-lib":">=2.0.0","minecraft":"~1.21.1"}"#,
            )
            .as_bytes(),
        ),
        ("META-INF/jars/inner.jar", &nested),
    ]);
    dir.write("outer.jar", &outer);
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution), ["inner-lib", "outer-mod"]);
    assert!(matches!(
        &resolution.mods[0].source,
        ModSource::Nested { chain, .. } if chain == &["META-INF/jars/inner.jar".to_owned()]
    ));
    assert_eq!(resolution.mods[0].sha256, sha256_hex(&nested));
    assert_eq!(resolution.mods[1].source.label(), "mods/outer.jar");
    assert_eq!(
        resolution.mods[0].source.label(),
        "mods/outer.jar!META-INF/jars/inner.jar"
    );
}

#[test]
fn missing_dependency_and_version_mismatch_are_reported() {
    let dir = TempMods::new();
    dir.write(
        "needs.jar",
        &mod_jar(
            "needs-mod",
            "1.0.0",
            r#""depends":{"not-installed":">=1.0.0"}"#,
        ),
    );
    dir.write(
        "old.jar",
        &mod_jar("old-mod", "1.0.0", r#""depends":{"minecraft":"~1.20.1"}"#),
    );
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(
        errors[0].contains("requires `not-installed` `>=1.0.0`, which is missing"),
        "{errors:?}"
    );
    assert!(
        errors[1].contains("requires `minecraft` `~1.20.1`, but 1.21.1 is present"),
        "{errors:?}"
    );
}

#[test]
fn builtins_satisfy_common_fabric_dependencies() {
    let dir = TempMods::new();
    dir.write(
        "common.jar",
        &mod_jar(
            "common-mod",
            "1.0.0",
            r#""depends":{"fabricloader":">=0.16.0","minecraft":"~1.21.1","java":">=21"}"#,
        ),
    );
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution), ["common-mod"]);
}

#[test]
fn duplicate_ids_fail() {
    let dir = TempMods::new();
    dir.write("a.jar", &mod_jar("same-mod", "1.0.0", ""));
    dir.write("b.jar", &mod_jar("same-mod", "2.0.0", ""));
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert!(
        errors[0].contains("duplicate mod id `same-mod`"),
        "{errors:?}"
    );
}

#[test]
fn client_only_mods_are_skipped_on_the_server() {
    let dir = TempMods::new();
    dir.write(
        "client.jar",
        &mod_jar("client-mod", "1.0.0", r#""environment":"client""#),
    );
    dir.write(
        "server.jar",
        &mod_jar("server-mod", "1.0.0", r#""environment":"server""#),
    );
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution), ["server-mod"]);
    assert_eq!(resolution.skipped.len(), 1);
    assert_eq!(resolution.skipped[0].id, "client-mod");
    assert!(resolution.skipped[0].reason.contains("client-only"));
}

#[test]
fn breaks_and_conflicts_fail_with_the_reason() {
    let dir = TempMods::new();
    dir.write(
        "breaker.jar",
        &mod_jar("breaker-mod", "1.0.0", r#""breaks":{"minecraft":">=1.21"}"#),
    );
    dir.write("other.jar", &mod_jar("other-mod", "1.0.0", ""));
    dir.write(
        "conflicting.jar",
        &mod_jar(
            "conflicting-mod",
            "1.0.0",
            r#""conflicts":{"other-mod":">=1.0.0"}"#,
        ),
    );
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(
        errors.iter().any(|e| e.contains("breaks `minecraft`")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("conflicts `other-mod`")),
        "{errors:?}"
    );
}

#[test]
fn circular_dependencies_are_reported_and_independent_mods_order_deterministically() {
    let dir = TempMods::new();
    dir.write(
        "a.jar",
        &mod_jar("mod-a", "1.0.0", r#""depends":{"mod-b":">=1.0.0"}"#),
    );
    dir.write(
        "b.jar",
        &mod_jar("mod-b", "1.0.0", r#""depends":{"mod-a":">=1.0.0"}"#),
    );
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("circular dependency:"), "{errors:?}");

    let dir = TempMods::new();
    dir.write(
        "app.jar",
        &mod_jar(
            "app",
            "1.0.0",
            r#""depends":{"lib":">=1.0.0","util":">=1.0.0"}"#,
        ),
    );
    dir.write(
        "util.jar",
        &mod_jar("util", "1.0.0", r#""depends":{"lib":">=1.0.0"}"#),
    );
    dir.write("lib.jar", &mod_jar("lib", "1.0.0", ""));
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution)[0], "lib");
    assert_eq!(ids(&resolution)[2], "app");
}

#[test]
fn provides_and_recommends_work() {
    let dir = TempMods::new();
    dir.write(
        "provider.jar",
        &mod_jar("provider-mod", "3.1.0", r#""provides":["virtual-api"]"#),
    );
    dir.write(
        "user.jar",
        &mod_jar(
            "user-mod",
            "1.0.0",
            r#""depends":{"virtual-api":">=3.0.0"},"recommends":{"nice-to-have":">=1.0.0"}"#,
        ),
    );
    let resolution = resolve(&dir.mods(), &builtins(), &ResolveOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ids(&resolution), ["provider-mod", "user-mod"]);
    assert_eq!(resolution.warnings.len(), 1);
    assert!(resolution.warnings[0].contains("recommends `nice-to-have`"));
}

#[test]
fn non_fabric_jars_are_refused_with_their_ecosystem() {
    let dir = TempMods::new();
    dir.write("bukkit.jar", &zip(&[("plugin.yml", b"name: Test\n")]));
    dir.write(
        "neoforge.jar",
        &zip(&[("META-INF/neoforge.mods.toml", b"modLoader=\"javafml\"\n")]),
    );
    dir.write(
        "forge.jar",
        &zip(&[("META-INF/mods.toml", b"modLoader=\"javafml\"\n")]),
    );
    dir.write(
        "plain.jar",
        &zip(&[("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n")]),
    );
    dir.write("notzip.jar", b"this is not a jar");
    dir.write("badmeta.jar", &zip(&[("fabric.mod.json", b"{not json")]));
    dir.write(
        "badnested.jar",
        &mod_jar(
            "bad-nested",
            "1.0.0",
            r#""jars":[{"file":"META-INF/jars/missing.jar"}]"#,
        ),
    );
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 7, "{errors:?}");
    assert!(
        errors.iter().any(|e| e.contains("put it into plugins/")),
        "{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|e| e.contains("NeoForge mods are not supported yet")),
        "{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|e| e.contains("Forge mods are not supported")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("no fabric.mod.json")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("not a readable jar")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("invalid fabric.mod.json")),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.contains("missing nested jar")),
        "{errors:?}"
    );
}

#[test]
fn neoforge_jars_report_their_mods_and_required_ranges() {
    let dir = TempMods::new();
    let descriptor = r#"
modLoader="javafml"
loaderVersion="[4,)"

[[mods]]
modId="examplemod"
version="1.2.3"
displayName="Example Mod"

[[dependencies.examplemod]]
modId="neoforge"
type="required"
versionRange="[21.1.0,)"

[[dependencies.examplemod]]
modId="minecraft"
type="required"
versionRange="[1.21.1,1.21.2)"
"#;
    dir.write(
        "neo.jar",
        &zip(&[("META-INF/neoforge.mods.toml", descriptor.as_bytes())]),
    );
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let message = &errors[0];
    assert!(
        message.contains("NeoForge mod `examplemod` 1.2.3 is not supported yet"),
        "{message}"
    );
    assert!(
        message.contains("examplemod -> neoforge [21.1.0,)"),
        "{message}"
    );
    assert!(
        message.contains("examplemod -> minecraft [1.21.1,1.21.2)"),
        "{message}"
    );
}

#[test]
fn pins_allow_only_listed_jars() {
    let dir = TempMods::new();
    let jar = mod_jar("pinned-mod", "1.0.0", "");
    let sha = sha256_hex(&jar);
    dir.write("pinned.jar", &jar);
    let allowed = ResolveOptions {
        pins: parse_pins(&format!("pinned-mod={}", sha.to_uppercase())),
        ..ResolveOptions::default()
    };
    assert_eq!(
        ids(&resolve(&dir.mods(), &builtins(), &allowed).unwrap_or_else(|e| panic!("{e:?}"))),
        ["pinned-mod"]
    );
    let refused = ResolveOptions {
        pins: parse_pins("other=0000"),
        ..ResolveOptions::default()
    };
    let errors = resolve(&dir.mods(), &builtins(), &refused).unwrap_err();
    assert!(
        errors[0].contains("is not allowed by mods.pins"),
        "{errors:?}"
    );
}

#[test]
fn reserved_builtin_ids_and_other_files_in_mods() {
    let dir = TempMods::new();
    dir.write("fake-mc.jar", &mod_jar("minecraft", "1.21.1", ""));
    dir.write("readme.txt", b"not a mod");
    dir.write(".hidden.jar", &mod_jar("hidden-mod", "1.0.0", ""));
    let errors = resolve(&dir.mods(), &builtins(), &ResolveOptions::default()).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("reserved for the built-in mod"),
        "{errors:?}"
    );
    let _ = Path::new("unused");
}
