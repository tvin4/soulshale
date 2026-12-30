//! Whole-server end-to-end test of the NeoForge layer's official mode: the real `soulshale`
//! binary starts with `plugins/neoforge/`, `SOULSHALE_NEOFORGE_MODE=official` and a NeoForge test
//! mod in `mods/`; the plugin downloads the pinned official NeoForge 21.1.268 installer, installs
//! the patched Minecraft 1.21.1 server into its cache and boots it with genuine ModLauncher/FML.
//! The test drives `/neoforge` on the Soulshale console, checks the configuration-phase transfer
//! packet from Soulshale's port, then restarts Soulshale with `SOULSHALE_FORWARD_TO` and checks
//! that a status ping on Soulshale's port is answered by the official NeoForge server (raw TCP
//! forwarding), and stops everything cleanly. Set `SOULSHALE_CREATE_JAR` to also load unmodified
//! Create 6.0.10 in the official server.
//!
//! Ignored by default because it needs the server binary and the plugin library built first and
//! downloads the NeoForge installer/Minecraft libraries on the first run:
//! `cargo build -p soulshale -p soulshale-neoforge-layer`, then
//! `cargo test -p soulshale-neoforge-layer --test official_server_e2e -- --ignored --nocapture`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use soulshale_neoforge::build::{build_host, build_test_mod, find_java, repo_root};
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| repo_root().join("target"), PathBuf::from)
}

fn server_binary() -> PathBuf {
    let name = if cfg!(windows) {
        "soulshale.exe"
    } else {
        "soulshale"
    };
    target_dir().join("debug").join(name)
}

fn plugin_library() -> PathBuf {
    let name = if cfg!(windows) {
        "soulshale_neoforge_layer.dll"
    } else if cfg!(target_os = "macos") {
        "libsoulshale_neoforge_layer.dylib"
    } else {
        "libsoulshale_neoforge_layer.so"
    };
    target_dir().join("debug").join(name)
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// The `soulshale:ticks` counter (`"soulshale:ticks":<n>L` in SNBT) of a logged block entity.
fn ticks_in(line: &str) -> Option<u64> {
    const KEY: &str = "soulshale:ticks";
    let start = line.find(KEY)? + KEY.len();
    let rest = line[start..].trim_start_matches('"').strip_prefix(':')?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The `soulshale:angle` float (`"soulshale:angle":<n>f` in SNBT) of a logged block entity.
fn angle_in(line: &str) -> Option<f64> {
    const KEY: &str = "soulshale:angle";
    let start = line.find(KEY)? + KEY.len();
    let rest = line[start..].trim_start_matches('"').strip_prefix(':')?;
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    digits.parse().ok()
}

struct Server {
    child: Child,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(server_dir: &Path, envs: &[(&str, String)], official_port: u16) -> Self {
        let binary = server_binary();
        let mut command = Command::new(&binary);
        command
            .current_dir(server_dir)
            .env("SOULSHALE_EULA", "true")
            .env("SOULSHALE_JAVA", find_java())
            .env("SOULSHALE_NEOFORGE_MODE", "official")
            .env("SOULSHALE_NEOFORGE_PORT", official_port.to_string())
            .env("SOULSHALE_NEOFORGE_TRANSFER_HOST", "127.0.0.1")
            .env(
                "SOULSHALE_NEOFORGE_OFFICIAL_DIR",
                target_dir()
                    .join("neoforge-official-e2e")
                    .join("install")
                    .display()
                    .to_string(),
            )
            .env(
                "SOULSHALE_NEOFORGE_INSTALLER_DIR",
                target_dir()
                    .join("neoforge-official")
                    .join("installer")
                    .display()
                    .to_string(),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }
        let mut child = command
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", binary.display()));
        let lines = Arc::new(Mutex::new(Vec::new()));
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        for stream in [
            Box::new(stdout) as Box<dyn std::io::Read + Send>,
            Box::new(stderr) as Box<dyn std::io::Read + Send>,
        ] {
            let lines = Arc::clone(&lines);
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    eprintln!("{line}");
                    lines.lock().unwrap().push(line);
                }
            });
        }
        Self { child, lines }
    }

    fn count(&self) -> usize {
        self.lines.lock().unwrap().len()
    }

    fn wait_for(&self, from: usize, needle: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self
                .lines
                .lock()
                .unwrap()
                .iter()
                .skip(from)
                .any(|line| line.contains(needle))
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    fn command(&mut self, command: &str, expect: &str, timeout: Duration) {
        let from = self.count();
        eprintln!(">>> {command}");
        writeln!(self.child.stdin.as_mut().unwrap(), "{command}").unwrap();
        self.child.stdin.as_mut().unwrap().flush().unwrap();
        assert!(
            self.wait_for(from, expect, timeout),
            "expected `{expect}` after `/{command}`; recent output:\n{}",
            self.recent(from)
        );
    }

    /// The first line at or after `from` containing `needle`, once it appears.
    fn wait_for_line(&self, from: usize, needle: &str, timeout: Duration) -> Option<String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(line) = self
                .lines
                .lock()
                .unwrap()
                .iter()
                .skip(from)
                .find(|line| line.contains(needle))
                .cloned()
            {
                return Some(line);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    }

    fn recent(&self, from: usize) -> String {
        self.lines
            .lock()
            .unwrap()
            .iter()
            .skip(from.saturating_sub(5))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn all_contains(&self, needle: &str) -> bool {
        self.lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains(needle))
    }
}

#[test]
#[ignore = "starts Soulshale + the official NeoForge server; run after `cargo build -p soulshale -p soulshale-neoforge-layer`, see the module docs"]
fn soulshale_runs_the_official_neoforge_server_with_mods() {
    let binary = server_binary();
    let plugin = plugin_library();
    assert!(
        binary.is_file(),
        "{} is missing: run `cargo build -p soulshale -p soulshale-neoforge-layer` first",
        binary.display()
    );
    assert!(
        plugin.is_file(),
        "{} is missing: run `cargo build -p soulshale -p soulshale-neoforge-layer` first",
        plugin.display()
    );
    let work = target_dir().join("neoforge-e2e-official");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let runtime = ensure_runtime_in(
        &target_dir().join("neoforge-prototype").join("runtime"),
        &manifest().unwrap(),
        &mut |line| eprintln!("{line}"),
    )
    .unwrap();
    let host_jar = build_host(&work, &runtime).unwrap_or_else(|e| panic!("{e}"));
    let test_mod = build_test_mod(&work, &runtime, &host_jar).unwrap_or_else(|e| panic!("{e}"));

    let server = work.join("server");
    let plugin_dir = server.join("plugins").join("neoforge");
    let mods_dir = server.join("mods");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    std::fs::create_dir_all(&mods_dir).unwrap();
    std::fs::copy(&plugin, plugin_dir.join(plugin.file_name().unwrap())).unwrap();
    std::fs::copy(
        repo_root().join("crates/soulshale-neoforge-layer/plugin.toml"),
        plugin_dir.join("plugin.toml"),
    )
    .unwrap();
    std::fs::copy(
        &test_mod,
        mods_dir.join("soulshale_neoforge_test-1.0.0.jar"),
    )
    .unwrap();
    let mut expected_mods = 1usize;
    let mut wanted_display =
        "soulshale_neoforge_test 1.0.0 (Soulshale NeoForge Test Mod)".to_owned();
    if let Some(create) = std::env::var_os("SOULSHALE_CREATE_JAR").map(PathBuf::from) {
        assert!(
            create.is_file(),
            "SOULSHALE_CREATE_JAR {} is missing",
            create.display()
        );
        let name = create.file_name().unwrap().to_os_string();
        std::fs::copy(&create, mods_dir.join(name)).unwrap();
        expected_mods += 1;
        // Jars are scanned in sorted file-name order: create-... comes before soulshale_....
        wanted_display = format!("create 6.0.10 (Create), {wanted_display}");
    }
    std::fs::write(server.join("eula.txt"), "eula=true\n").unwrap();
    let soulshale_port = free_port();
    let official_port = free_port();
    std::fs::write(
        server.join("server.properties"),
        format!(
            "online-mode=false\nserver-port={soulshale_port}\nlevel-name=world\nview-distance=4\nsimulation-distance=4\nmotd=NeoForge official E2E\n",
        ),
    )
    .unwrap();

    let mut srv = Server::start(&server, &[], official_port);
    // Wait for Soulshale's own listener (official-server log lines are forwarded with the
    // `[neoforge] NeoForge server:` prefix, so `Listening on 0.0.0.0:<port>` is Soulshale's).
    let listening = srv.wait_for(
        0,
        &format!("Listening on 0.0.0.0:{soulshale_port}"),
        Duration::from_secs(360),
    );
    if !listening {
        let recent = srv.recent(0);
        let _ = srv.child.kill();
        panic!("Soulshale server did not start:\n{recent}");
    }
    let from_done = srv.count();
    assert!(
        srv.wait_for(from_done, "Done (", Duration::from_secs(120)),
        "Soulshale server did not finish starting:\n{}",
        srv.recent(from_done)
    );
    assert!(
        srv.all_contains("NeoForge official: real NeoForge 21.1.268 server ready on port"),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains(
            "@@ FML_TEST_MOD_CONSTRUCTED id=soulshale_neoforge_test bus=net.neoforged.bus.EventBus"
        ),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains(&format!(
            "NeoForge official: loaded {expected_mods} mod(s): {wanted_display}"
        )),
        "{}",
        srv.recent(0)
    );
    if std::env::var_os("SOULSHALE_CREATE_JAR").is_some() {
        for needle in [
            "Create 6.0.10 (create)",
            "Flywheel 1.0.6 (flywheel)",
            "Ponder 1.0.82+mc1.21.1 (ponder)",
            "Create 6.0.10 initializing!",
        ] {
            assert!(
                srv.all_contains(needle),
                "missing `{needle}` in:\n{}",
                srv.recent(0)
            );
        }
    }
    srv.command(
        "neoforge",
        &format!("NeoForge official: {wanted_display} (real NeoForge 21.1.268 server on port"),
        Duration::from_secs(20),
    );

    // The companion bridge mod exports the official backend's real registries to Soulshale.
    assert!(
        srv.all_contains("NeoForge official: bridge registry snapshot blocks="),
        "{}",
        srv.recent(0)
    );
    srv.command(
        "neoforge registry",
        "NeoForge registry: blocks=",
        Duration::from_secs(20),
    );
    let (probe_block, find_expect) = if std::env::var_os("SOULSHALE_CREATE_JAR").is_some() {
        srv.command(
            "neoforge registry create",
            "NeoForge registry `create`: blocks=",
            Duration::from_secs(20),
        );
        assert!(
            srv.all_contains("create:acacia_window"),
            "{}",
            srv.recent(0)
        );
        (
            "create:cogwheel",
            "NeoForge registry: create:cogwheel is in blocks",
        )
    } else {
        (
            "minecraft:stone",
            "NeoForge registry: minecraft:stone is in blocks",
        )
    };
    srv.command(
        &format!("neoforge find {probe_block}"),
        find_expect,
        Duration::from_secs(20),
    );
    let from_bridge = srv.count();
    srv.command(
        &format!("neoforge cmd soulshale-bridge place-spawn {probe_block}"),
        &format!("NeoForge official: sent `soulshale-bridge place-spawn {probe_block}`"),
        Duration::from_secs(20),
    );
    assert!(
        srv.wait_for(
            from_bridge,
            &format!("soulshale-bridge placed {probe_block}"),
            Duration::from_secs(15)
        ),
        "{}",
        srv.recent(from_bridge)
    );
    srv.command(
        "neoforge world",
        "NeoForge world: minecraft:overworld",
        Duration::from_secs(20),
    );
    assert!(
        srv.all_contains(probe_block),
        "world snapshot missing {probe_block}:\n{}",
        srv.recent(from_bridge)
    );
    if std::env::var_os("SOULSHALE_CREATE_JAR").is_some() {
        // The plugin wrote the bridge registry manifest; the server registered the foreign
        // blocks/items from it into Soulshale's own dynamic registry before the world started,
        // including Create's block state properties and block entity types.
        assert!(
            srv.all_contains("Dynamic registry: registered 643 block(s) and 699 item(s)"),
            "{}",
            srv.recent(0)
        );
        assert!(
            srv.all_contains("block(s) with properties")
                && srv.all_contains("block entity type(s)"),
            "dynamic registry summary missing properties/block entities:\n{}",
            srv.recent(0)
        );
        // Every dynamic state/item/block entity type got its official client registry id from
        // the bridge (Create 6.0.10 on NeoForge 21.1.268).
        assert!(
            srv.all_contains(
                "28891 client state id(s), 699 item id(s), 114 block entity type id(s) mapped"
            ),
            "dynamic registry summary missing official client id remap:\n{}",
            srv.recent(0)
        );
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(server.join("dynamic-registry.json")).unwrap(),
        )
        .unwrap();
        let official_states = manifest["official_block_states"].as_object().unwrap();
        let official_items = manifest["official_item_ids"].as_object().unwrap();
        let official_bes = manifest["official_block_entity_type_ids"]
            .as_object()
            .unwrap();
        assert_eq!(official_states.len(), 643);
        assert_eq!(official_items.len(), 699);
        assert_eq!(official_bes.len(), 114);
        let cogwheel_states = official_states["create:cogwheel"]["states"]
            .as_array()
            .unwrap();
        assert_eq!(cogwheel_states.len(), 6);
        assert!(
            cogwheel_states
                .iter()
                .all(|s| s["id"].as_u64().is_some_and(|id| id > 0))
        );
        assert_eq!(official_items["create:andesite_alloy"].as_u64(), Some(1538));
        assert_eq!(official_bes["create:simple_kinetic"].as_u64(), Some(46));
        assert!(manifest["official_menu_ids"].is_object());
        // The mod jars' Vanilla-format and Create processing recipes load natively when their
        // `neoforge:conditions` are met (Create's compatibility recipes for absent mods are
        // skipped, as are serializers the server does not implement yet).
        assert!(
            srv.all_contains("Mod recipes: loaded 1347 of 1347 supported recipe(s)"),
            "mod jar recipes missing:\n{}",
            srv.recent(0)
        );
        assert!(
            srv.all_contains("0 failed, 22 skipped with unsupported serializer(s)"),
            "unsupported mod recipe serializers not reported:\n{}",
            srv.recent(0)
        );
        assert!(
            srv.all_contains("515 skipped by conditions"),
            "neoforge:conditions skipping not reported:\n{}",
            srv.recent(0)
        );
        assert!(
            srv.all_contains(
                "Loaded 1549 crafting, 136 cooking, 577 stonecutter and 33 smithing recipes"
            ),
            "recipe summary missing Create recipes:\n{}",
            srv.recent(0)
        );
        // Mod jars' block loot tables load natively as well (Create ships one loot table per
        // block), so breaking a dynamic mod block drops its mod item.
        assert!(
            srv.all_contains("Mod loot tables: loaded 640 of 640 table(s)"),
            "mod jar loot tables missing:\n{}",
            srv.recent(0)
        );
        assert!(
            srv.all_contains("0 failed, 0 skipped by conditions, 0 already loaded"),
            "mod loot table summary unexpected:\n{}",
            srv.recent(0)
        );
        let mod_packs: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(server.join("mod-packs.json")).unwrap())
                .unwrap();
        let extra_jars = mod_packs["jars"].as_array().unwrap();
        assert!(
            extra_jars.iter().any(|jar| jar
                .as_str()
                .is_some_and(|path| path.contains("neoforge") && path.ends_with("-universal.jar"))),
            "mod-packs.json missing the NeoForge universal jar: {extra_jars:?}"
        );
        srv.command(
            "neoforge native item create:andesite_alloy",
            "NeoForge native item: create:andesite_alloy x1 created",
            Duration::from_secs(20),
        );
        // Place a dynamic Create block with non-default state properties in Soulshale's Rust
        // world, read it back, then exercise its generic block entity (NBT merge, ticking).
        let from_native = srv.count();
        srv.command(
            "neoforge native place create:cogwheel[axis=x,waterlogged=false]",
            "NeoForge native: scheduled place `create:cogwheel[axis=x,waterlogged=false]` at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_native,
                "NeoForge native: placed create:cogwheel[axis=x,waterlogged=false] at (5, 100, 7)",
                Duration::from_secs(30)
            ),
            "{}",
            srv.recent(from_native)
        );
        let from_get = srv.count();
        srv.command(
            "neoforge native get",
            "NeoForge native: scheduled get at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_get,
                "NeoForge native: (5, 100, 7) is create:cogwheel[axis=x,waterlogged=false]",
                Duration::from_secs(15)
            ),
            "{}",
            srv.recent(from_get)
        );
        // The bridge declared a block entity type for create:cogwheel; placing it creates the
        // generic ticking block entity with that registry id.
        let from_be = srv.count();
        srv.command(
            "neoforge native be",
            "NeoForge native: scheduled block entity read at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let first = srv
            .wait_for_line(
                from_be,
                "NeoForge native: block entity at (5, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| panic!("no native block entity:\n{}", srv.recent(from_be)));
        assert!(
            first.contains("id:\"create:") && first.contains("soulshale:ticks"),
            "unexpected block entity: {first}"
        );
        let ticks_before = ticks_in(&first).unwrap_or_else(|| panic!("no ticks in {first}"));
        // Merge custom NBT into the block entity and read it back.
        let from_merge = srv.count();
        srv.command(
            "neoforge native be merge {Source:42}",
            "NeoForge native: scheduled block entity merge at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_merge,
                "NeoForge native: merged {Source:42} into block entity at (5, 100, 7)",
                Duration::from_secs(15)
            ),
            "{}",
            srv.recent(from_merge)
        );
        let from_be_merged = srv.count();
        srv.command(
            "neoforge native be",
            "NeoForge native: scheduled block entity read at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let merged = srv
            .wait_for_line(
                from_be_merged,
                "NeoForge native: block entity at (5, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| {
                panic!(
                    "no native block entity after merge:\n{}",
                    srv.recent(from_be_merged)
                )
            });
        assert!(
            merged.contains("Source:42") && merged.contains("id:\"create:"),
            "merged block entity: {merged}"
        );
        // The generic ticker runs in block ticking chunks (forced chunk (0, 0)): once its
        // neighbours finish loading the counter keeps moving while the merged data stays.
        let ticks_after_merge = ticks_in(&merged).unwrap_or_else(|| panic!("no ticks in {merged}"));
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut ticks_after = ticks_after_merge;
        while Instant::now() < deadline && ticks_after <= ticks_after_merge {
            std::thread::sleep(Duration::from_secs(2));
            let from_be_ticked = srv.count();
            srv.command(
                "neoforge native be",
                "NeoForge native: scheduled block entity read at (5, 100, 7)",
                Duration::from_secs(20),
            );
            let ticked = srv
                .wait_for_line(
                    from_be_ticked,
                    "NeoForge native: block entity at (5, 100, 7) is {",
                    Duration::from_secs(15),
                )
                .unwrap_or_else(|| {
                    panic!(
                        "no native block entity while waiting for ticks:\n{}",
                        srv.recent(from_be_ticked)
                    )
                });
            assert!(
                ticked.contains("Source:42") && ticked.contains("id:\"create:"),
                "generic block entity lost data while ticking: {ticked}"
            );
            ticks_after = ticks_in(&ticked).unwrap_or_else(|| panic!("no ticks in {ticked}"));
        }
        assert!(
            ticks_after > ticks_after_merge,
            "generic block entity did not tick: before={ticks_after_merge}, after={ticks_after}"
        );

        // Create's simple kinetic block entity semantics: place a coaxial shaft next to the
        // cogwheel, give the cogwheel a Speed, and check that the shaft adopts the speed and
        // source and keeps rotating (angle advances by convertToAngular).
        let from_shaft = srv.count();
        srv.command(
            "neoforge native place at 6 100 7 create:shaft[axis=x,waterlogged=false]",
            "NeoForge native: scheduled place `create:shaft[axis=x,waterlogged=false]` at (6, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_shaft,
                "NeoForge native: placed create:shaft[axis=x,waterlogged=false] at (6, 100, 7) changed=true",
                Duration::from_secs(30)
            ),
            "{}",
            srv.recent(from_shaft)
        );
        let from_shaft_be = srv.count();
        srv.command(
            "neoforge native be at 6 100 7",
            "NeoForge native: scheduled block entity read at (6, 100, 7)",
            Duration::from_secs(20),
        );
        let shaft_before = srv
            .wait_for_line(
                from_shaft_be,
                "NeoForge native: block entity at (6, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| panic!("no shaft block entity:\n{}", srv.recent(from_shaft_be)));
        assert!(
            shaft_before.contains("id:\"create:simple_kinetic\"")
                && shaft_before.contains("Speed:0.0f"),
            "unexpected initial shaft block entity: {shaft_before}"
        );
        srv.command(
            "neoforge native be merge {Speed:16.0f}",
            "NeoForge native: merged {Speed:16.0f} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let from_probe_speed = srv.count();
        srv.command(
            "neoforge native be",
            "NeoForge native: scheduled block entity read at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let probe_speed = srv
            .wait_for_line(
                from_probe_speed,
                "NeoForge native: block entity at (5, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| panic!("no probe block entity:\n{}", srv.recent(from_probe_speed)));
        assert!(
            probe_speed.contains("Speed:16.0f") && probe_speed.contains("Source:42"),
            "probe lost Source:42 on Speed merge: {probe_speed}"
        );
        // Wait for the coaxial shaft to adopt Speed and Source from the cogwheel.
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut shaft_line = None;
        while Instant::now() < deadline {
            let from = srv.count();
            srv.command(
                "neoforge native be at 6 100 7",
                "NeoForge native: scheduled block entity read at (6, 100, 7)",
                Duration::from_secs(20),
            );
            let line = srv
                .wait_for_line(
                    from,
                    "NeoForge native: block entity at (6, 100, 7) is {",
                    Duration::from_secs(15),
                )
                .unwrap_or_else(|| panic!("no shaft block entity:\n{}", srv.recent(from)));
            if line.contains("Speed:16.0f") && line.contains("Source:[I;5,100,7]") {
                shaft_line = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let shaft_line = shaft_line.unwrap_or_else(|| {
            panic!(
                "shaft did not adopt Speed/Source from the cogwheel:\n{}",
                srv.recent(0)
            )
        });
        let angle_a = angle_in(&shaft_line).unwrap_or_else(|| panic!("no angle in {shaft_line}"));
        std::thread::sleep(Duration::from_secs(2));
        let from_angle = srv.count();
        srv.command(
            "neoforge native be at 6 100 7",
            "NeoForge native: scheduled block entity read at (6, 100, 7)",
            Duration::from_secs(20),
        );
        let shaft_after = srv
            .wait_for_line(
                from_angle,
                "NeoForge native: block entity at (6, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| panic!("no shaft block entity:\n{}", srv.recent(from_angle)));
        let angle_b = angle_in(&shaft_after).unwrap_or_else(|| panic!("no angle in {shaft_after}"));
        assert!(
            shaft_after.contains("Speed:16.0f") && shaft_after.contains("Source:[I;5,100,7]"),
            "shaft lost its kinetic state: {shaft_line} -> {shaft_after}"
        );
        assert!(
            (angle_b - angle_a).rem_euclid(360.0) > 1.0,
            "shaft did not rotate: {angle_a} -> {angle_b}"
        );

        // A creative motor drives a separate shaft/cogwheel cluster with Create's meshing
        // ratios: motor(facing=west, ScrollValue 16) -> shaft -> small cogwheel -> side
        // small cogwheel (-1) -> large cogwheel (-0.5).
        for (x, y, z, block) in [
            (12, 100, 7, "create:creative_motor[facing=west]"),
            (11, 100, 7, "create:shaft[axis=x,waterlogged=false]"),
            (10, 100, 7, "create:cogwheel[axis=x,waterlogged=false]"),
            (10, 100, 8, "create:cogwheel[axis=x,waterlogged=false]"),
            (10, 99, 9, "create:large_cogwheel[axis=x,waterlogged=false]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let read_be = |srv: &mut Server, x: i32, y: i32, z: i32| -> String {
            let from = srv.count();
            srv.command(
                &format!("neoforge native be at {x} {y} {z}"),
                &format!("NeoForge native: scheduled block entity read at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            srv.wait_for_line(
                from,
                &format!("NeoForge native: block entity at ({x}, {y}, {z}) is {{"),
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| panic!("no block entity at ({x}, {y}, {z}):\n{}", srv.recent(from)))
        };
        // Wait for the motor network to reach the shaft and the meshed cogwheels.
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut cluster = None;
        while Instant::now() < deadline {
            let shaft = read_be(&mut srv, 11, 100, 7);
            let side = read_be(&mut srv, 10, 100, 8);
            let large = read_be(&mut srv, 10, 99, 9);
            if shaft.contains("Speed:-16.0f")
                && shaft.contains("Source:[I;12,100,7]")
                && side.contains("Speed:16.0f")
                && side.contains("Source:[I;12,100,7]")
                && large.contains("Speed:-8.0f")
                && large.contains("Source:[I;12,100,7]")
            {
                cluster = Some((shaft, side, large));
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let (motor_shaft, meshed_small, meshed_large) = cluster.unwrap_or_else(|| {
            panic!(
                "motor/cogwheel meshing network did not settle:\n{}",
                srv.recent(0)
            )
        });
        let motor = read_be(&mut srv, 12, 100, 7);
        assert!(
            motor.contains("Speed:-16.0f") && motor.contains("id:\"create:motor\""),
            "creative motor block entity: {motor}"
        );
        assert!(
            motor.contains("\"soulshale:stress\"")
                && motor.contains("\"soulshale:capacity\"")
                && motor.contains("\"soulshale:overstressed\":0b"),
            "Create stress metadata missing on the motor network: {motor}"
        );
        // A real Create water wheel with no flowing water stays stopped at FlowScore 0.
        let from_wheel = srv.count();
        srv.command(
            "neoforge native place at 13 100 8 create:water_wheel[facing=west]",
            "NeoForge native: scheduled place `create:water_wheel[facing=west]` at (13, 100, 8)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_wheel,
                "NeoForge native: placed create:water_wheel[facing=west] at (13, 100, 8) changed=true",
                Duration::from_secs(30)
            ),
            "{}",
            srv.recent(from_wheel)
        );
        let wheel = read_be(&mut srv, 13, 100, 8);
        assert!(
            wheel.contains("id:\"create:water_wheel\"")
                && wheel.contains("Speed:0.0f")
                && wheel.contains("FlowScore:0"),
            "water wheel block entity: {wheel}"
        );
        assert!(
            angle_in(&motor_shaft).is_some(),
            "shaft rotation angle missing: {motor_shaft}"
        );
        assert!(
            meshed_small.contains("Speed:16.0f") && meshed_large.contains("Speed:-8.0f"),
            "meshing ratios wrong: {meshed_small} / {meshed_large}"
        );
        // Create's millstone processing: a creative motor below drives `create:millstone` and
        // its input inventory with clay is milled by the `create:milling` recipe loaded from
        // Create's jar (`create:milling/clay`: clay -> 4 clay balls in 50 ticks).
        for (x, y, z, block) in [
            (5, 100, 7, "create:millstone"),
            (5, 99, 7, "create:creative_motor[facing=up]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let input_snbt = "{InputInventory:{Size:1,Items:[{Slot:0,id:\"minecraft:clay\",count:1}]}}";
        srv.command(
            &format!("neoforge native be merge {input_snbt}"),
            &format!("NeoForge native: merged {input_snbt} into block entity at (5, 100, 7)"),
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut milled = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:millstone\"")
                && line.contains("id:\"minecraft:clay_ball\"")
                && line.contains("count:4")
            {
                milled = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let milled = milled.unwrap_or_else(|| {
            panic!(
                "millstone did not mill clay into 4 clay balls:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            milled.contains("Speed:16.0f") && milled.contains("Source:[I;5,99,7]"),
            "millstone kinetic state: {milled}"
        );
        // Create's mechanical press (`create:mechanical_press`) over a depot and a basin: a
        // creative motor beside the press drives its horizontal shaft (facing west -> axis X,
        // the motor faces east into it). Over the depot (`create:depot`) it presses sugar cane
        // into paper (`create:pressing/sugar_cane`), and over the basin (`create:basin`) it
        // compacts nine snow blocks into ice (`create:compacting/ice`).
        for (x, y, z, block) in [(5, 100, 7, "create:depot")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let held_depot = "{HeldItem:{Item:{id:\"minecraft:sugar_cane\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}}";
        srv.command(
            &format!("neoforge native be merge {held_depot}"),
            "NeoForge native: merged {HeldItem:{Item:{id:\"minecraft:sugar_cane\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        for (x, y, z, block) in [
            (5, 102, 7, "create:mechanical_press[facing=west]"),
            (4, 102, 7, "create:creative_motor[facing=east]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut pressed = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:depot\"")
                && line.contains("id:\"minecraft:paper\"")
                && line.contains("HeldItem:")
            {
                pressed = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let pressed = pressed.unwrap_or_else(|| {
            panic!(
                "press did not turn sugar cane into paper on the depot:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !pressed.contains("sugar_cane"),
            "depot still holds sugar cane: {pressed}"
        );
        let press_depot = read_be(&mut srv, 5, 102, 7);
        assert!(
            press_depot.contains("id:\"create:mechanical_press\"")
                && press_depot.contains("Speed:16.0f")
                && press_depot.contains("Source:[I;4,102,7]")
                && press_depot.contains("Mode:1"),
            "press kinetic/behaviour state over the depot: {press_depot}"
        );
        // Replace the depot with a basin holding nine snow blocks; the running press switches
        // to its basin mode and compacts them into ice.
        for (x, y, z, block) in [(5, 100, 7, "create:basin")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let basin_items = "{InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:snow_block\",count:1},{Slot:1,id:\"minecraft:snow_block\",count:1},{Slot:2,id:\"minecraft:snow_block\",count:1},{Slot:3,id:\"minecraft:snow_block\",count:1},{Slot:4,id:\"minecraft:snow_block\",count:1},{Slot:5,id:\"minecraft:snow_block\",count:1},{Slot:6,id:\"minecraft:snow_block\",count:1},{Slot:7,id:\"minecraft:snow_block\",count:1},{Slot:8,id:\"minecraft:snow_block\",count:1}]}}";
        srv.command(
            &format!("neoforge native be merge {basin_items}"),
            "NeoForge native: merged {InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:snow_block\",count:1},{Slot:1,id:\"minecraft:snow_block\",count:1},{Slot:2,id:\"minecraft:snow_block\",count:1},{Slot:3,id:\"minecraft:snow_block\",count:1},{Slot:4,id:\"minecraft:snow_block\",count:1},{Slot:5,id:\"minecraft:snow_block\",count:1},{Slot:6,id:\"minecraft:snow_block\",count:1},{Slot:7,id:\"minecraft:snow_block\",count:1},{Slot:8,id:\"minecraft:snow_block\",count:1}]}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut compacted = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:basin\"")
                && line.contains("OutputItems:")
                && line.contains("id:\"minecraft:ice\"")
            {
                compacted = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let compacted = compacted.unwrap_or_else(|| {
            panic!(
                "press did not compact basin snow blocks into ice:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !compacted.contains("snow_block"),
            "basin input not consumed: {compacted}"
        );
        let press_basin = read_be(&mut srv, 5, 102, 7);
        assert!(
            press_basin.contains("id:\"create:mechanical_press\"")
                && press_basin.contains("Speed:16.0f")
                && press_basin.contains("Source:[I;4,102,7]")
                && press_basin.contains("Mode:2"),
            "press kinetic/behaviour state over the basin: {press_basin}"
        );
        // Create's crushing wheels (`create:crushing_wheel`): two wheels of axis x separated by
        // the probe block (5, 100, 7) along z, driven in opposite directions (a motor facing
        // east at (4, 100, 6) gives the wheel at (5, 100, 6) +16, a motor facing west at
        // (6, 100, 8) gives the wheel at (5, 100, 8) -16), place a
        // `create:crushing_wheel_controller[facing=down]` in the gap. Gravel merged into its
        // 32-slot `Inventory` is crushed by Create's `create:crushing/gravel` recipe (250 ticks,
        // sand plus chance flint/clay) and inserted into the depot below at (5, 99, 7).
        // Clear the probe block (the basin of the press test) so the controller can occupy the gap.
        for (x, y, z, block) in [(5, 99, 7, "create:depot"), (5, 100, 7, "minecraft:air")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        for (x, y, z, block) in [
            (5, 100, 6, "create:crushing_wheel[axis=x]"),
            (5, 100, 8, "create:crushing_wheel[axis=x]"),
            (4, 100, 6, "create:creative_motor[facing=east]"),
            (6, 100, 8, "create:creative_motor[facing=west]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let from_controller = srv.count();
        srv.command(
            "neoforge native get",
            "NeoForge native: scheduled get at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_controller,
                "NeoForge native: (5, 100, 7) is create:crushing_wheel_controller[facing=down]",
                Duration::from_secs(15)
            ),
            "crushing wheel controller not placed in the gap:\n{}",
            srv.recent(from_controller)
        );
        let crushing_inventory = "{Inventory:{Size:32,Items:[{Slot:0,id:\"minecraft:gravel\",count:1}],ProcessingTime:0.0f,RecipeTime:0.0f,AppliedRecipe:0b}}";
        srv.command(
            &format!("neoforge native be merge {crushing_inventory}"),
            "NeoForge native: merged {Inventory:{Size:32,Items:[{Slot:0,id:\"minecraft:gravel\",count:1}],ProcessingTime:0.0f,RecipeTime:0.0f,AppliedRecipe:0b}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut crushed = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 99, 7);
            if line.contains("id:\"create:depot\"") && line.contains("id:\"minecraft:sand\"") {
                crushed = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let crushed = crushed.unwrap_or_else(|| {
            panic!(
                "crushing wheels did not crush gravel into sand on the depot below:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            crushed.contains("HeldItem:") && !crushed.contains("gravel"),
            "depot after crushing: {crushed}"
        );
        let controller_now = read_be(&mut srv, 5, 100, 7);
        assert!(
            controller_now.contains("id:\"create:crushing_wheel_controller\"")
                && controller_now.contains("Inventory:")
                && controller_now.contains("Items:[]")
                && !controller_now.contains("gravel")
                && controller_now.contains("Speed:"),
            "controller block entity after crushing: {controller_now}"
        );
        // Create's mechanical mixer (`create:mechanical_mixer`): the mixer at (5, 102, 7) is a
        // vertical small-cog block driven by a cogwheel (axis y) beside it at (6, 102, 7),
        // which a creative motor facing down above it at (6, 103, 7) drives at ScrollValue 32
        // (-32 on the cog, +32 on the mixer through the meshing -1). Medium speed
        // (|speed| >= 20) mixes the basin at the probe (5, 100, 7): Create's
        // `create:mixing/andesite_alloy` consumes andesite + iron nugget (tag c:nuggets/iron)
        // into create:andesite_alloy.
        for (x, y, z, block) in [(5, 100, 7, "create:basin")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let mixing_inputs = "{InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:andesite\",count:1},{Slot:1,id:\"minecraft:iron_nugget\",count:1}]}}";
        srv.command(
            &format!("neoforge native be merge {mixing_inputs}"),
            "NeoForge native: merged {InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:andesite\",count:1},{Slot:1,id:\"minecraft:iron_nugget\",count:1}]}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        for (x, y, z, block) in [
            (5, 102, 7, "create:mechanical_mixer"),
            (6, 102, 7, "create:cogwheel[axis=y,waterlogged=false]"),
            (6, 103, 7, "create:creative_motor[facing=down]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        srv.command(
            "neoforge native be merge at 6 103 7 {ScrollValue:32}",
            "NeoForge native: merged {ScrollValue:32} into block entity at (6, 103, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut mixed = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:basin\"")
                && line.contains("OutputItems:")
                && line.contains("id:\"create:andesite_alloy\"")
            {
                mixed = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let mixed = mixed.unwrap_or_else(|| {
            panic!(
                "mechanical mixer did not mix andesite + iron nugget into andesite alloy:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !mixed.contains("minecraft:andesite") && !mixed.contains("minecraft:iron_nugget"),
            "basin input not consumed by mixing: {mixed}"
        );
        let mixer = read_be(&mut srv, 5, 102, 7);
        assert!(
            mixer.contains("id:\"create:mechanical_mixer\"")
                && mixer.contains("Speed:32.0f")
                && mixer.contains("Source:[I;6,103,7]")
                && mixer.contains("Running:")
                && mixer.contains("Ticks:"),
            "mixer block entity: {mixer}"
        );
        // Create's deployer (`create:deployer`): the deployer at (5, 102, 7) faces down over
        // the depot at the probe (5, 100, 7) and is driven by the creative motor at (4, 102, 7)
        // facing east (rotation axis x for the default axis_along_first=true, +16 speed,
        // timer step |speed * 2| = 32). Holding oak planks, it runs Create's
        // `create:deploying/cogwheel` recipe on the depot's create:shaft, consuming the planks
        // into create:cogwheel.
        for (x, y, z, block) in [(5, 100, 7, "create:depot")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let shaft_on_depot = "{HeldItem:{Item:{id:\"create:shaft\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}}";
        srv.command(
            &format!("neoforge native be merge {shaft_on_depot}"),
            "NeoForge native: merged {HeldItem:{Item:{id:\"create:shaft\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        for (x, y, z, block) in [(5, 102, 7, "create:deployer[facing=down]")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let planks_in_deployer = "{HeldItem:{id:\"minecraft:oak_planks\",count:1},Inventory:[{Slot:0b,id:\"minecraft:oak_planks\",count:1}]}";
        srv.command(
            &format!("neoforge native be merge at 5 102 7 {planks_in_deployer}"),
            "NeoForge native: merged {HeldItem:{id:\"minecraft:oak_planks\",count:1},Inventory:[{Slot:0b,id:\"minecraft:oak_planks\",count:1}]} into block entity at (5, 102, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut deployed = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:depot\"") && line.contains("id:\"create:cogwheel\"") {
                deployed = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let deployed = deployed.unwrap_or_else(|| {
            panic!(
                "deployer did not deploy oak planks onto a shaft into a cogwheel:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            deployed.contains("HeldItem:") && !deployed.contains("create:shaft"),
            "depot after deploying: {deployed}"
        );
        let deployer = read_be(&mut srv, 5, 102, 7);
        assert!(
            deployer.contains("id:\"create:deployer\"")
                && deployer.contains("Speed:16.0f")
                && deployer.contains("Source:[I;4,102,7]")
                && deployer.contains("State:")
                && deployer.contains("Timer:")
                && deployer.contains("HeldItem:")
                && !deployer.contains("oak_planks"),
            "deployer block entity: {deployer}"
        );
        // Create's mechanical saw (`create:mechanical_saw`): an upward-facing saw at the probe
        // (5, 100, 7) is driven by a creative motor at (4, 100, 7) facing east with
        // ScrollValue 64 (facing up -> rotation axis x, +64 speed, timer step |64| / 24 =
        // 2.667/tick). Merged with create:andesite_alloy in its 32-slot ProcessingInventory at
        // ProcessingTime -1 (start), the saw's matching recipe list holds Create's
        // `create:cutting/andesite_alloy` (6 create:shaft) plus four Create stonecutting
        // recipes; as with Create's `RecipeIndex` cycling (incremented before the pick) the
        // first cut uses `create:andesite_bars_from_andesite_alloy_stonecutting`
        // (4 create:andesite_bars), inserted into the depot at (5, 100, 6) in the item
        // movement direction (north for positive speed).
        for (x, y, z, block) in [
            (5, 100, 7, "create:mechanical_saw[facing=up]"),
            (4, 100, 7, "create:creative_motor[facing=east]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        srv.command(
            "neoforge native be merge at 4 100 7 {ScrollValue:64}",
            "NeoForge native: merged {ScrollValue:64} into block entity at (4, 100, 7)",
            Duration::from_secs(20),
        );
        for (x, y, z, block) in [(5, 100, 6, "create:depot")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let saw_input = "{Inventory:{Size:32,Items:[{Slot:0,id:\"create:andesite_alloy\",count:1}],ProcessingTime:-1.0f,RecipeTime:0.0f,AppliedRecipe:0b},RecipeIndex:0}";
        srv.command(
            &format!("neoforge native be merge {saw_input}"),
            "NeoForge native: merged {Inventory:{Size:32,Items:[{Slot:0,id:\"create:andesite_alloy\",count:1}],ProcessingTime:-1.0f,RecipeTime:0.0f,AppliedRecipe:0b},RecipeIndex:0} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut sawed = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 6);
            if line.contains("id:\"create:depot\"")
                && line.contains("id:\"create:andesite_bars\"")
                && line.contains("count:4")
            {
                sawed = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let sawed = sawed.unwrap_or_else(|| {
            panic!(
                "saw did not cut andesite alloy into 4 andesite bars on the depot:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !sawed.contains("andesite_alloy"),
            "depot after sawing: {sawed}"
        );
        let saw = read_be(&mut srv, 5, 100, 7);
        assert!(
            saw.contains("id:\"create:saw\"")
                && saw.contains("Speed:64.0f")
                && saw.contains("Source:[I;4,100,7]")
                && saw.contains("RecipeIndex:")
                && saw.contains("Inventory:")
                && saw.contains("Items:[]")
                && !saw.contains("andesite_alloy"),
            "saw block entity: {saw}"
        );
        // Create's encased fan (`create:encased_fan`): a motor at (2, 100, 7) facing east
        // drives the fan at (3, 100, 7) facing east (+16 speed, shaft on its back face); the
        // air current passes through the soul campfire at (4, 100, 7) (haunting catalyst) and
        // reaches the depot at the probe (5, 100, 7) with sweet berries: Create's
        // `create:haunting/glow_berries` turns them into glow berries after the 151-tick fan
        // timer (1 + 150 * ((1 - 1) / 16 + 1)).
        for (x, y, z, block) in [
            (2, 100, 7, "create:creative_motor[facing=east]"),
            (3, 100, 7, "create:encased_fan[facing=east]"),
            (4, 100, 7, "minecraft:soul_campfire"),
            (5, 100, 7, "create:depot"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z}) changed=true"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let berries_on_depot = "{HeldItem:{Item:{id:\"minecraft:sweet_berries\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}}";
        srv.command(
            &format!("neoforge native be merge {berries_on_depot}"),
            "NeoForge native: merged {HeldItem:{Item:{id:\"minecraft:sweet_berries\",count:1},Pos:0.25f,PrevPos:0.25f,Offset:0f,PrevOffset:0f,InSegment:0,Angle:0,InDirection:1}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut haunted = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:depot\"")
                && line.contains("id:\"minecraft:glow_berries\"")
                && !line.contains("sweet_berries")
            {
                haunted = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let haunted = haunted.unwrap_or_else(|| {
            panic!(
                "fan did not haunt sweet berries into glow berries on the depot:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            haunted.contains("HeldItem:") && !haunted.contains("sweet_berries"),
            "depot after fan haunting: {haunted}"
        );
        let fan = read_be(&mut srv, 3, 100, 7);
        assert!(
            fan.contains("id:\"create:encased_fan\"")
                && fan.contains("Speed:16.0f")
                && fan.contains("Source:[I;2,100,7]"),
            "encased fan block entity: {fan}"
        );
        // Create's kinetic transmission blocks (`create:clutch`, `create:gearshift`,
        // `create:gearbox`) in a clean row at y=95: a creative motor at (2, 95, 7) facing east
        // feeds +16 speed into the block at (3, 95, 7) and the axial shaft at (4, 95, 7).
        // A redstone block at (3, 96, 7) syncs the `powered` state through
        // `Level.hasNeighborSignal`: the powered clutch stops the output shaft while its input
        // side keeps spinning, the powered gearshift inverts the output to -16, and an
        // unpowered gearshift passes +16. The gearbox (axis=y, shafts on the faces
        // perpendicular to y) with the motor on its west face gives the east and north shafts
        // -16 and the south shaft +16 (Create's gearbox axis-sign rules).
        for (x, y, z, block) in [
            (3, 96, 7, "minecraft:air"),
            (2, 95, 7, "create:creative_motor[facing=east]"),
            (3, 95, 7, "create:clutch[axis=x,powered=false]"),
            (4, 95, 7, "create:shaft[axis=x,waterlogged=false]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut clutch_driven = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 4, 95, 7);
            if line.contains("Speed:16.0f") && line.contains("Source:[I;2,95,7]") {
                clutch_driven = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let clutch_driven = clutch_driven.unwrap_or_else(|| {
            panic!(
                "unpowered clutch did not pass motor speed to the output shaft:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !clutch_driven.contains("-16.0f"),
            "clutch output shaft: {clutch_driven}"
        );
        let clutch = read_be(&mut srv, 3, 95, 7);
        assert!(
            clutch.contains("id:\"create:clutch\"")
                && clutch.contains("Speed:16.0f")
                && clutch.contains("Source:[I;2,95,7]"),
            "clutch block entity: {clutch}"
        );
        for (x, y, z, block) in [(3, 96, 7, "minecraft:redstone_block")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut blocked = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 4, 95, 7);
            if line.contains("Speed:0.0f") && !line.contains("Source:") {
                blocked = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(
            blocked.is_some(),
            "powered clutch did not stop the output shaft:\n{}",
            srv.recent(0)
        );
        let clutch_powered = read_be(&mut srv, 3, 95, 7);
        assert!(
            clutch_powered.contains("id:\"create:clutch\"")
                && clutch_powered.contains("Speed:16.0f")
                && clutch_powered.contains("Source:[I;2,95,7]"),
            "powered clutch input side: {clutch_powered}"
        );
        for (x, y, z, block) in [(3, 95, 7, "create:gearshift[axis=x,powered=false]")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut inverted = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 4, 95, 7);
            if line.contains("Speed:-16.0f") && line.contains("Source:[I;2,95,7]") {
                inverted = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(
            inverted.is_some(),
            "powered gearshift did not invert the output shaft to -16:\n{}",
            srv.recent(0)
        );
        let gearshift = read_be(&mut srv, 3, 95, 7);
        assert!(
            gearshift.contains("id:\"create:gearshift\"")
                && gearshift.contains("Speed:16.0f")
                && gearshift.contains("Source:[I;2,95,7]"),
            "gearshift block entity: {gearshift}"
        );
        for (x, y, z, block) in [(3, 96, 7, "minecraft:air")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut restored = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 4, 95, 7);
            if line.contains("Speed:16.0f")
                && !line.contains("-16.0f")
                && line.contains("Source:[I;2,95,7]")
            {
                restored = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(
            restored.is_some(),
            "unpowered gearshift did not restore the output shaft to +16:\n{}",
            srv.recent(0)
        );
        for (x, y, z, block) in [
            (3, 95, 7, "create:gearbox[axis=y]"),
            (3, 95, 8, "create:shaft[axis=z,waterlogged=false]"),
            (3, 95, 6, "create:shaft[axis=z,waterlogged=false]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut gearbox_east = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 4, 95, 7);
            if line.contains("Speed:-16.0f") && line.contains("Source:[I;2,95,7]") {
                gearbox_east = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(
            gearbox_east.is_some(),
            "gearbox east output shaft did not get -16:\n{}",
            srv.recent(0)
        );
        let gearbox_be = read_be(&mut srv, 3, 95, 7);
        assert!(
            gearbox_be.contains("id:\"create:gearbox\"")
                && gearbox_be.contains("Speed:16.0f")
                && gearbox_be.contains("Source:[I;2,95,7]"),
            "gearbox block entity: {gearbox_be}"
        );
        let south = read_be(&mut srv, 3, 95, 8);
        assert!(
            south.contains("Speed:16.0f") && south.contains("Source:[I;2,95,7]"),
            "gearbox south output shaft: {south}"
        );
        let north = read_be(&mut srv, 3, 95, 6);
        assert!(
            north.contains("Speed:-16.0f") && north.contains("Source:[I;2,95,7]"),
            "gearbox north output shaft: {north}"
        );
        // Create's `create:item_application` recipes through a deployer's USE mode world
        // interaction: a deployer at (3, 94, 7) facing down, driven by a creative motor at
        // (2, 94, 7) facing east, holds create:andesite_alloy and targets the stripped oak log
        // two blocks below at (3, 92, 7). Create's
        // `create:item_application/andesite_casing_from_log` (tag c:stripped_logs +
        // create:andesite_alloy) turns the log into a create:andesite_casing block and consumes
        // the deployer's held alloy.
        for (x, y, z, block) in [
            (3, 92, 7, "minecraft:stripped_oak_log[axis=y]"),
            (3, 94, 7, "create:deployer[facing=down]"),
            (2, 94, 7, "create:creative_motor[facing=east]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let alloy_in_deployer = "{HeldItem:{id:\"create:andesite_alloy\",count:1},Inventory:[{Slot:0b,id:\"create:andesite_alloy\",count:1}]}";
        srv.command(
            &format!("neoforge native be merge at 3 94 7 {alloy_in_deployer}"),
            "NeoForge native: merged {HeldItem:{id:\"create:andesite_alloy\",count:1},Inventory:[{Slot:0b,id:\"create:andesite_alloy\",count:1}]} into block entity at (3, 94, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut converted = None;
        while Instant::now() < deadline {
            let from_get = srv.count();
            srv.command(
                "neoforge native get at 3 92 7",
                "NeoForge native: scheduled get at (3, 92, 7)",
                Duration::from_secs(20),
            );
            if let Some(line) = srv.wait_for_line(
                from_get,
                "NeoForge native: (3, 92, 7) is ",
                Duration::from_secs(15),
            ) && line.contains("create:andesite_casing")
            {
                converted = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(
            converted.is_some(),
            "deployer did not apply item_application to the stripped log:\n{}",
            srv.recent(0)
        );
        let item_app_deployer = read_be(&mut srv, 3, 94, 7);
        assert!(
            item_app_deployer.contains("id:\"create:deployer\"")
                && !item_app_deployer.contains("andesite_alloy"),
            "deployer block entity after item application: {item_app_deployer}"
        );
        // Create's mechanical mixer shapeless crafting fallback (`allowShapelessInMixer`):
        // the mixer at (5, 102, 7) over the basin at (5, 100, 7), driven by the cogwheel at
        // (6, 102, 7) and the creative motor at (6, 103, 7) facing down with ScrollValue 32
        // (mixer speed 32), crafts the vanilla shapeless `minecraft:book` recipe (3 paper +
        // 1 leather -> book) with Create's default duration 100.
        for (x, y, z, block) in [
            (5, 100, 7, "create:basin"),
            (5, 102, 7, "create:mechanical_mixer"),
            (6, 102, 7, "create:cogwheel[axis=y,waterlogged=false]"),
            (6, 103, 7, "create:creative_motor[facing=down]"),
        ] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        srv.command(
            "neoforge native be merge at 6 103 7 {ScrollValue:32}",
            "NeoForge native: merged {ScrollValue:32} into block entity at (6, 103, 7)",
            Duration::from_secs(20),
        );
        let shapeless_inputs = "{InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:paper\",count:3},{Slot:1,id:\"minecraft:leather\",count:1}]}}";
        srv.command(
            &format!("neoforge native be merge {shapeless_inputs}"),
            "NeoForge native: merged {InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:paper\",count:3},{Slot:1,id:\"minecraft:leather\",count:1}]}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut crafted = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:basin\"")
                && line.contains("OutputItems:")
                && line.contains("id:\"minecraft:book\"")
            {
                crafted = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let crafted = crafted.unwrap_or_else(|| {
            panic!(
                "mechanical mixer did not craft the shapeless book recipe:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !crafted.contains("minecraft:paper") && !crafted.contains("minecraft:leather"),
            "basin inputs not consumed by shapeless crafting: {crafted}"
        );
        let shapeless_mixer = read_be(&mut srv, 5, 102, 7);
        assert!(
            shapeless_mixer.contains("id:\"create:mechanical_mixer\"")
                && shapeless_mixer.contains("Speed:32.0f")
                && shapeless_mixer.contains("Source:[I;6,103,7]"),
            "mixer block entity after shapeless crafting: {shapeless_mixer}"
        );
        // Create's blaze burner (`create:blaze_burner`, block entity `create:blaze_heater`) as
        // the basin's heat source: a kindled burner below the basin (`fuelLevel:1`,
        // `burnTimeRemaining:5000`) satisfies the `heated` requirement of
        // `create:mixing/brass_ingot` (c:ingots/copper + c:ingots/zinc -> 2 create:brass_ingot).
        for (x, y, z, block) in [(5, 99, 7, "create:blaze_burner[facing=north]")] {
            let from = srv.count();
            srv.command(
                &format!("neoforge native place at {x} {y} {z} {block}"),
                &format!("NeoForge native: scheduled place `{block}` at ({x}, {y}, {z})"),
                Duration::from_secs(20),
            );
            assert!(
                srv.wait_for(
                    from,
                    &format!("NeoForge native: placed {block} at ({x}, {y}, {z})"),
                    Duration::from_secs(30)
                ),
                "{}",
                srv.recent(from)
            );
        }
        let burner_fuel = "{fuelLevel:1,burnTimeRemaining:5000}";
        srv.command(
            &format!("neoforge native be merge at 5 99 7 {burner_fuel}"),
            "NeoForge native: merged {fuelLevel:1,burnTimeRemaining:5000} into block entity at (5, 99, 7)",
            Duration::from_secs(20),
        );
        let brass_inputs = "{InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:copper_ingot\",count:1},{Slot:1,id:\"create:zinc_ingot\",count:1}]}}";
        srv.command(
            &format!("neoforge native be merge {brass_inputs}"),
            "NeoForge native: merged {InputItems:{Size:9,Items:[{Slot:0,id:\"minecraft:copper_ingot\",count:1},{Slot:1,id:\"create:zinc_ingot\",count:1}]}} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut brass = None;
        while Instant::now() < deadline {
            let line = read_be(&mut srv, 5, 100, 7);
            if line.contains("id:\"create:basin\"")
                && line.contains("id:\"create:brass_ingot\"")
                && line.contains("count:2")
            {
                brass = Some(line);
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let brass = brass.unwrap_or_else(|| {
            panic!(
                "heated mixing with a blaze burner did not produce brass ingots:\n{}",
                srv.recent(0)
            )
        });
        assert!(
            !brass.contains("copper_ingot") && !brass.contains("zinc_ingot"),
            "basin inputs not consumed by heated mixing: {brass}"
        );
        let heater = read_be(&mut srv, 5, 99, 7);
        assert!(
            heater.contains("id:\"create:blaze_heater\"")
                && heater.contains("fuelLevel:1")
                && !heater.contains("burnTimeRemaining:5000"),
            "blaze burner block entity after heated mixing: {heater}"
        );
        // Restore the probe block entity expected by the restart persistence checks below
        // (cogwheel with Speed 16 and the integer Source:42, driving the shaft at (6, 100, 7)).
        let from_restore = srv.count();
        srv.command(
            "neoforge native place at 5 100 7 create:cogwheel[axis=x,waterlogged=false]",
            "NeoForge native: scheduled place `create:cogwheel[axis=x,waterlogged=false]` at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_restore,
                "NeoForge native: placed create:cogwheel[axis=x,waterlogged=false] at (5, 100, 7) changed=true",
                Duration::from_secs(30)
            ),
            "{}",
            srv.recent(from_restore)
        );
        srv.command(
            "neoforge native be merge {Speed:16.0f,Source:42}",
            "NeoForge native: merged {Speed:16.0f,Source:42} into block entity at (5, 100, 7)",
            Duration::from_secs(20),
        );
    }

    // A client connecting to Soulshale's own port gets a configuration-phase transfer packet to
    // the official NeoForge server (`127.0.0.1:<official_port>` by default in official mode)
    // before `update_enabled_features`, so even NeoForge clients (which reject non-NeoForge
    // servers during configuration) are sent to the official server.
    {
        use soulshale_protocol::client::TestClient;
        use soulshale_protocol::packets::common::ClientInfo;
        use soulshale_protocol::packets::configuration::serverbound::ClientInformation;
        use soulshale_protocol::packets::handshake::Intent;
        use soulshale_protocol::sets::ClientboundConfiguration;
        use std::net::TcpStream;

        let from_join = srv.count();
        let stream = TcpStream::connect(("127.0.0.1", soulshale_port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let mut client = TestClient::new(stream);
        client
            .handshake("localhost", soulshale_port, Intent::Login)
            .unwrap();
        client.login("TransferProbe", None).unwrap();
        client
            .send(&ClientInformation(ClientInfo::default()))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut transfer = None;
        while Instant::now() < deadline && transfer.is_none() {
            let raw = client
                .recv_raw()
                .unwrap_or_else(|e| panic!("recv before transfer failed: {e:?}"));
            if let ClientboundConfiguration::Transfer(t) =
                ClientboundConfiguration::decode(&raw).unwrap()
            {
                transfer = Some(t);
            }
        }
        let transfer = transfer.unwrap_or_else(|| {
            panic!("no configuration transfer; log:\n{}", srv.recent(from_join))
        });
        assert_eq!(transfer.host, "127.0.0.1");
        assert_eq!(transfer.port, i32::from(official_port));
        eprintln!(
            ">>> client TransferProbe got configuration transfer to {}:{}",
            transfer.host, transfer.port
        );
    }
    let from = srv.count();
    eprintln!(">>> stop");
    writeln!(srv.child.stdin.as_mut().unwrap(), "stop").unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = srv.child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = srv.child.kill();
            panic!("server did not stop:\n{}", srv.recent(from));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        status.success(),
        "server exited with {status}:\n{}",
        srv.recent(from)
    );
    assert!(
        srv.all_contains(&format!(
            "NeoForge: stopping the official server with {expected_mods} mod(s) loaded"
        )),
        "{}",
        srv.recent(from)
    );

    // Raw TCP forwarding on Soulshale's own port: with SOULSHALE_FORWARD_TO pointing at the
    // official NeoForge port, accepted connections are piped byte-for-byte to the official
    // server (NeoForge clients connect directly, no transfer/reconnect, no second public port).
    let official_port2 = free_port();
    let soulshale_port2 = free_port();
    std::fs::write(
        server.join("server.properties"),
        format!(
            "online-mode=false\nserver-port={soulshale_port2}\nlevel-name=world\nview-distance=4\nsimulation-distance=4\nmotd=Soulshale native world\n",
        ),
    )
    .unwrap();
    let mut srv = Server::start(
        &server,
        &[
            (
                "SOULSHALE_FORWARD_TO",
                format!("127.0.0.1:{official_port2}"),
            ),
            ("SOULSHALE_NEOFORGE_TRANSFER", "off".to_owned()),
        ],
        official_port2,
    );
    let started = srv.wait_for(
        0,
        &format!("Listening on 0.0.0.0:{soulshale_port2}"),
        Duration::from_secs(360),
    );
    if !started {
        let recent = srv.recent(0);
        let _ = srv.child.kill();
        panic!("Soulshale server did not start (raw forward):\n{recent}");
    }
    let from_done = srv.count();
    assert!(
        srv.wait_for(from_done, "Done (", Duration::from_secs(120)),
        "Soulshale server did not finish starting (raw forward):\n{}",
        srv.recent(from_done)
    );
    assert!(
        srv.all_contains("Forwarding every connection on")
            && srv.all_contains(&format!(
                "raw TCP to 127.0.0.1:{official_port2} (SOULSHALE_FORWARD_TO)"
            )),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains(&format!(
            "NeoForge official: real NeoForge 21.1.268 server ready on port {official_port2}"
        )),
        "{}",
        srv.recent(0)
    );
    if std::env::var_os("SOULSHALE_CREATE_JAR").is_some() {
        // Dynamic registry entries (with their state properties and block entity types) come
        // back from the manifest after the restart; the Create block placed in Soulshale's own
        // world, its state properties and its block entity NBT persisted in the Rust world save.
        assert!(
            srv.all_contains("Dynamic registry: registered 643 block(s) and 699 item(s)"),
            "{}",
            srv.recent(0)
        );
        let from_get2 = srv.count();
        srv.command(
            "neoforge native get",
            "NeoForge native: scheduled get at (5, 100, 7)",
            Duration::from_secs(20),
        );
        assert!(
            srv.wait_for(
                from_get2,
                "NeoForge native: (5, 100, 7) is create:cogwheel[axis=x,waterlogged=false]",
                Duration::from_secs(15)
            ),
            "dynamic block state did not persist across restart:\n{}",
            srv.recent(from_get2)
        );
        let from_be2 = srv.count();
        srv.command(
            "neoforge native be",
            "NeoForge native: scheduled block entity read at (5, 100, 7)",
            Duration::from_secs(20),
        );
        let reloaded = srv
            .wait_for_line(
                from_be2,
                "NeoForge native: block entity at (5, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| {
                panic!(
                    "no dynamic block entity after restart:\n{}",
                    srv.recent(from_be2)
                )
            });
        assert!(
            reloaded.contains("Source:42")
                && reloaded.contains("id:\"create:")
                && ticks_in(&reloaded).is_some_and(|ticks| ticks > 0),
            "dynamic block entity NBT did not persist across restart: {reloaded}"
        );
        // The shaft driven by the cogwheel keeps its persisted kinetic state (Speed/Source).
        let from_shaft2 = srv.count();
        srv.command(
            "neoforge native be at 6 100 7",
            "NeoForge native: scheduled block entity read at (6, 100, 7)",
            Duration::from_secs(20),
        );
        let shaft2 = srv
            .wait_for_line(
                from_shaft2,
                "NeoForge native: block entity at (6, 100, 7) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| {
                panic!(
                    "no shaft block entity after restart:\n{}",
                    srv.recent(from_shaft2)
                )
            });
        assert!(
            shaft2.contains("Speed:16.0f")
                && shaft2.contains("Source:[I;5,100,7]")
                && angle_in(&shaft2).is_some(),
            "shaft kinetic state did not persist across restart: {shaft2}"
        );
        // The motor-driven meshed cogwheel keeps its persisted kinetic network state too.
        let from_large2 = srv.count();
        srv.command(
            "neoforge native be at 10 99 9",
            "NeoForge native: scheduled block entity read at (10, 99, 9)",
            Duration::from_secs(20),
        );
        let large2 = srv
            .wait_for_line(
                from_large2,
                "NeoForge native: block entity at (10, 99, 9) is {",
                Duration::from_secs(15),
            )
            .unwrap_or_else(|| {
                panic!(
                    "no large cogwheel block entity after restart:\n{}",
                    srv.recent(from_large2)
                )
            });
        assert!(
            large2.contains("Speed:-8.0f")
                && large2.contains("Source:[I;12,100,7]")
                && angle_in(&large2).is_some(),
            "meshed large cogwheel state did not persist across restart: {large2}"
        );
    }
    {
        use soulshale_protocol::client::TestClient;
        use soulshale_protocol::packets::handshake::Intent;
        use std::net::TcpStream;

        let stream = TcpStream::connect(("127.0.0.1", soulshale_port2)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut client = TestClient::new(stream);
        client
            .handshake("localhost", soulshale_port2, Intent::Status)
            .unwrap();
        let json = client
            .status()
            .unwrap_or_else(|e| panic!("status through raw forward failed: {e:?}"));
        assert!(
            json.contains("Soulshale NeoForge runtime"),
            "status through Soulshale's port was not the official server: {json}"
        );
        assert!(
            !json.contains("Soulshale native world"),
            "status came from the native server instead of the official server: {json}"
        );
        eprintln!(">>> raw-forward status came from the official NeoForge server");
    }
    let from = srv.count();
    eprintln!(">>> stop (raw forward)");
    writeln!(srv.child.stdin.as_mut().unwrap(), "stop").unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = srv.child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = srv.child.kill();
            panic!("server did not stop:\n{}", srv.recent(from));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        status.success(),
        "server exited with {status}:\n{}",
        srv.recent(from)
    );
    assert!(
        srv.all_contains(&format!(
            "NeoForge: stopping the official server with {expected_mods} mod(s) loaded"
        )),
        "{}",
        srv.recent(from)
    );
}
