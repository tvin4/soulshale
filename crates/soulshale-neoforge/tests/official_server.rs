//! Real official NeoForge 21.1.268 server test: downloads the SHA-256-pinned official installer,
//! installs the patched Minecraft 1.21.1 server into `target/neoforge-official/install`, boots
//! genuine ModLauncher 11.0.5 + FML 4.0.45 with the Soulshale NeoForge test mod (and, when
//! `SOULSHALE_CREATE_JAR` points at `create-1.21.1-6.0.10.jar`, unmodified Create 6.0.10) and
//! waits for the vanilla `Done (...)` line before stopping the server cleanly.
//!
//! Needs network on the first run (the installer downloads Minecraft and NeoForge libraries into
//! the install folder, which is reused afterwards) and a JDK 21+. The install folder is a cache,
//! not part of the repository.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use soulshale_neoforge::bridge::{self, RegistrySnapshot, WorldSnapshot};
use soulshale_neoforge::build::{
    build_host, build_official_bridge_jar, build_test_mod, find_java, repo_root,
};
use soulshale_neoforge::official::{
    OfficialServer, OfficialServerConfig, configure_properties, ensure_installer_in,
    install_server_in, mods_dir, write_eula,
};
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

#[test]
fn official_neoforge_server_boots_with_a_real_mod() {
    let work = repo_root().join("target").join("neoforge-official");
    std::fs::create_dir_all(&work).unwrap();
    let runtime = ensure_runtime_in(&work.join("runtime"), &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let host_jar = build_host(&work, &runtime).unwrap_or_else(|e| panic!("{e}"));
    let test_mod = build_test_mod(&work, &runtime, &host_jar).unwrap_or_else(|e| panic!("{e}"));

    let install_dir = work.join("install");
    let installer = ensure_installer_in(&work.join("installer"), &mut |line| eprintln!("{line}"))
        .unwrap_or_else(|e| panic!("{e}"));
    install_server_in(&install_dir, &installer, &find_java(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));

    let mods = mods_dir(&install_dir);
    if mods.exists() {
        std::fs::remove_dir_all(&mods).unwrap();
    }
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::copy(&test_mod, mods.join("soulshale-neoforge-test-1.0.0.jar")).unwrap();
    let classpath = bridge::library_jars(&install_dir).unwrap_or_else(|e| panic!("{e}"));
    let bridge_jar = build_official_bridge_jar(&install_dir.join(bridge::BRIDGE_DIR), &classpath)
        .unwrap_or_else(|e| panic!("{e}"));
    std::fs::copy(&bridge_jar, mods.join(bridge::BRIDGE_JAR)).unwrap();
    let _ = std::fs::remove_file(bridge::registry_path(&install_dir));
    let _ = std::fs::remove_file(bridge::world_path(&install_dir));
    let mut expected = vec![
        "NeoForge mod loading, version 21.1.268, for MC 1.21.1".to_owned(),
        "Starting minecraft server version 1.21.1".to_owned(),
        "Soulshale NeoForge Test Mod".to_owned(),
        "Soulshale Official Bridge".to_owned(),
        "@@ FML_TEST_MOD_CONSTRUCTED id=soulshale_neoforge_test bus=net.neoforged.bus.EventBus"
            .to_owned(),
    ];
    if let Some(create) = std::env::var_os("SOULSHALE_CREATE_JAR").map(PathBuf::from) {
        assert!(
            create.is_file(),
            "SOULSHALE_CREATE_JAR {} is missing",
            create.display()
        );
        let name = create.file_name().unwrap().to_os_string();
        std::fs::copy(&create, mods.join(name)).unwrap();
        expected.extend([
            "Create 6.0.10 (create)".to_owned(),
            "Flywheel 1.0.6 (flywheel)".to_owned(),
            "Ponder 1.0.82+mc1.21.1 (ponder)".to_owned(),
            "Create 6.0.10 initializing!".to_owned(),
        ]);
    }

    let port = free_port();
    write_eula(&install_dir).unwrap();
    configure_properties(&install_dir, port).unwrap();
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&lines);
    let logs = Arc::new(move |line: &str| {
        eprintln!("[official] {line}");
        sink.lock().unwrap().push(line.to_owned());
    });
    let config = OfficialServerConfig {
        java: find_java(),
        install_dir: install_dir.clone(),
        heap_mb: 2048,
        logs,
    };
    let mut server = OfficialServer::start(&config).unwrap_or_else(|e| panic!("{e}"));
    let ready = server
        .wait_ready(Duration::from_secs(240))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ready.contains("Done ("), "{ready}");

    // The companion mod exports the real registry snapshot once the server has started.
    let registry_file = bridge::registry_path(&install_dir);
    let deadline = Instant::now() + Duration::from_secs(10);
    let registry = loop {
        match RegistrySnapshot::load(&registry_file) {
            Ok(snapshot) => break snapshot,
            Err(e) if Instant::now() >= deadline => panic!("no bridge registry: {e}"),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    eprintln!("[official] bridge registry: {}", registry.summary());
    assert!(registry.contains("minecraft:stone"), "stone missing");
    assert!(registry.contains("minecraft:diamond"), "diamond missing");
    assert!(registry.contains("minecraft:chest"), "chest missing");
    let block = if std::env::var_os("SOULSHALE_CREATE_JAR").is_some() {
        assert!(
            registry.contains("create:cogwheel"),
            "Create block create:cogwheel missing from bridge registry: {}",
            registry.namespace_report("create", 8)
        );
        assert!(
            registry.contains("create:andesite_alloy"),
            "Create item create:andesite_alloy missing from bridge registry: {}",
            registry.namespace_report("create", 8)
        );
        assert!(registry.namespace_counts("create")[0] > 0);
        "create:cogwheel"
    } else {
        "minecraft:stone"
    };
    // Drive the official backend from its console: place a block at spawn and export that
    // world state through the bridge mod.
    server
        .command(&format!("soulshale-bridge place-spawn {block}"))
        .unwrap_or_else(|e| panic!("{e}"));
    let world_file = bridge::world_path(&install_dir);
    let deadline = Instant::now() + Duration::from_secs(10);
    let world = loop {
        match WorldSnapshot::load(&world_file) {
            Ok(snapshot) if snapshot.contains_block(block) => break snapshot,
            Ok(snapshot) if Instant::now() >= deadline => {
                panic!(
                    "world snapshot did not contain {block}: {}",
                    snapshot.summary(8)
                )
            }
            Err(e) if Instant::now() >= deadline => panic!("no bridge world snapshot: {e}"),
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    eprintln!("[official] bridge world: {}", world.summary(8));
    assert!(world.contains_block(block));
    server
        .stop(Duration::from_secs(30))
        .unwrap_or_else(|e| panic!("{e}"));
    let all = lines.lock().unwrap().join("\n");
    for needle in expected {
        assert!(all.contains(&needle), "missing `{needle}` in:\n{all}");
    }
}
