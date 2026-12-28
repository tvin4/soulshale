//! Bounded real ModLauncher 11.0.5 + FML 4.0.45 launch prototype.
//!
//! The test downloads the pinned runtime, compiles a minimal Mojang-named `minecraft` module
//! (`net.minecraft.server.Main`), a minimal built-in `neoforge` stub mod and the real
//! annotation/event-bus test mod, then starts `cpw.mods.bootstraplauncher.BootstrapLauncher`
//! with `--launchTarget forgeserver`. Real ModLauncher transforms and launches the minimal
//! `minecraft` module; FML discovers the mods, constructs both `@Mod` classes through its Java
//! language loader with a real `IEventBus`, and the test mod's listener runs on that bus.
//! Needs network on the first run (Maven) and a JDK 21+.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use soulshale_neoforge::build::{
    build_fml_game_jar, build_fml_neoforge_stub_jar, build_host, build_test_mod, find_java,
    repo_root, write_jar,
};
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};

const MODULE_PATH_JARS: [&str; 8] = [
    "bootstraplauncher-2.0.2.jar",
    "securejarhandler-3.0.8.jar",
    "asm-commons-9.10.1.jar",
    "asm-util-9.10.1.jar",
    "asm-analysis-9.10.1.jar",
    "asm-tree-9.10.1.jar",
    "asm-9.10.1.jar",
    "JarJarFileSystems-0.4.1.jar",
];

const IGNORE_LIST: &str = "bootstraplauncher-2.0.2.jar,securejarhandler-3.0.8.jar,asm-commons-9.10.1.jar,asm-util-9.10.1.jar,asm-analysis-9.10.1.jar,asm-tree-9.10.1.jar,asm-9.10.1.jar,JarJarFileSystems-0.4.1.jar";

fn work_dir() -> PathBuf {
    repo_root().join("target").join("neoforge-fml-probe")
}

fn copy(from: &Path, to: &Path) {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::copy(from, to).unwrap_or_else(|e| panic!("copy {} -> {}: {e}", from.display(), to.display()));
}

#[test]
fn modlauncher_bootstraps_fml_and_constructs_the_mod() {
    let work = work_dir();
    std::fs::create_dir_all(&work).unwrap();
    let runtime = ensure_runtime_in(&work.join("runtime"), &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));

    let host_jar = build_host(&work, &runtime).unwrap_or_else(|e| panic!("{e}"));
    let test_mod = build_test_mod(&work, &runtime, &host_jar).unwrap_or_else(|e| panic!("{e}"));
    let game_jar = build_fml_game_jar(&work).unwrap_or_else(|e| panic!("{e}"));
    let neoforge_stub =
        build_fml_neoforge_stub_jar(&work, &runtime).unwrap_or_else(|e| panic!("{e}"));

    let launch = work.join("launch");
    let _ = std::fs::remove_dir_all(&launch);
    let libraries = launch.join("libraries");
    std::fs::create_dir_all(libraries.join("net/minecraft/server/1.21.1-20240808.144430"))
        .unwrap();
    std::fs::create_dir_all(libraries.join("net/neoforged/neoforge/21.1.268")).unwrap();
    std::fs::create_dir_all(launch.join("mods")).unwrap();
    copy(
        &game_jar,
        &libraries.join(
            "net/minecraft/server/1.21.1-20240808.144430/server-1.21.1-20240808.144430-srg.jar",
        ),
    );
    write_jar(
        &libraries.join(
            "net/minecraft/server/1.21.1-20240808.144430/server-1.21.1-20240808.144430-extra.jar",
        ),
        &[("assets/.keep".to_owned(), Vec::new())],
    )
    .unwrap();
    copy(
        &neoforge_stub,
        &libraries.join("net/neoforged/neoforge/21.1.268/neoforge-21.1.268-universal.jar"),
    );
    write_jar(
        &libraries.join("net/neoforged/neoforge/21.1.268/neoforge-21.1.268-server.jar"),
        &[("data/.keep".to_owned(), Vec::new())],
    )
    .unwrap();
    copy(
        &test_mod,
        &launch.join("mods/soulshale-neoforge-test-1.0.0.jar"),
    );

    let by_name: HashMap<String, PathBuf> = runtime
        .iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                p.clone(),
            )
        })
        .collect();
    let module_path = MODULE_PATH_JARS
        .iter()
        .map(|name| by_name.get(*name).unwrap_or_else(|| panic!("missing runtime jar {name}")).clone())
        .collect::<Vec<_>>();
    let legacy = runtime
        .iter()
        .filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            !MODULE_PATH_JARS.contains(&name.as_ref())
        })
        .cloned()
        .collect::<Vec<_>>();
    let module_path = std::env::join_paths(&module_path).unwrap();
    let legacy = std::env::join_paths(&legacy).unwrap();

    let output = Command::new(find_java())
        .arg("-p")
        .arg(module_path)
        .args(["--add-modules", "ALL-MODULE-PATH"])
        .args(["--add-opens", "java.base/java.util.jar=cpw.mods.securejarhandler"])
        .args(["--add-opens", "java.base/java.lang.invoke=cpw.mods.securejarhandler"])
        .args(["--add-exports", "java.base/sun.security.util=cpw.mods.securejarhandler"])
        .args(["--add-exports", "jdk.naming.dns/com.sun.jndi.dns=java.naming"])
        .arg("-Djava.net.preferIPv6Addresses=system")
        .arg(format!("-DignoreList={IGNORE_LIST}"))
        .arg("-Dfml.pluginLayerLibraries=")
        .arg("-Dfml.gameLayerLibraries=")
        .arg("-DlibraryDirectory=libraries")
        .arg(format!("-DlegacyClassPath={}", legacy.to_string_lossy()))
        .arg("cpw.mods.bootstraplauncher.BootstrapLauncher")
        .args(["--launchTarget", "forgeserver"])
        .args(["--fml.neoForgeVersion", "21.1.268"])
        .args(["--fml.fmlVersion", "4.0.45"])
        .args(["--fml.mcVersion", "1.21.1"])
        .args(["--fml.neoFormVersion", "20240808.144430"])
        .current_dir(&launch)
        .output()
        .unwrap_or_else(|e| panic!("cannot start Bootstraplauncher: {e}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let all = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success(),
        "Bootstraplauncher exited with {}:\n{all}",
        output.status
    );
    for needle in [
        "ModLauncher 11.0.5",
        "soulshale_neoforge_test",
        "NeoForge minimal probe",
        "@@ MINECRAFT_MAIN module=minecraft",
        "@@ NEOFORGE_STUB_CONSTRUCTED bus=net.neoforged.bus.EventBus",
        "@@ FML_TEST_MOD_CONSTRUCTED id=soulshale_neoforge_test bus=net.neoforged.bus.EventBus",
        "@@ FML_GATHER_DONE errors=false",
        "@@ MAIN_MODLIST mod=dev.soulshale.neoforgertest.NeoForgeTestMod initialized=injected fired=hello+lambda",
    ] {
        assert!(all.contains(needle), "missing `{needle}` in:\n{all}");
    }
}
