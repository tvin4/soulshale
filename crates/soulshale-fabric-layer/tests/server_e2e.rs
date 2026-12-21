//! Whole-server end-to-end test of the Fabric layer: the real `soulshale` binary starts with
//! the layer plugin in `plugins/fabric/`, the test mod (with its Mixin and nested mod) in
//! `mods/`, and console commands drive the mods' commands through the running server.
//!
//! Ignored by default because it needs the server binary and the plugin library built first:
//! `cargo build -p soulshale -p soulshale-fabric-layer`, then
//! `cargo test -p soulshale-fabric-layer --test server_e2e -- --ignored --nocapture`.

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

use soulshale_fabric::build::{build_layer, build_test_mods, find_java, repo_root};
use soulshale_fabric::runtime::{CACHE_DIR, ensure_runtime_in, manifest};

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
        "soulshale_fabric_layer.dll"
    } else if cfg!(target_os = "macos") {
        "libsoulshale_fabric_layer.dylib"
    } else {
        "libsoulshale_fabric_layer.so"
    };
    target_dir().join("debug").join(name)
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

struct Server {
    child: Child,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(server_dir: &Path) -> Self {
        let binary = server_binary();
        let mut child = Command::new(&binary)
            .current_dir(server_dir)
            .env("SOULSHALE_EULA", "true")
            .env("SOULSHALE_JAVA", find_java())
            .env("SOULSHALE_FABRIC_HEAP_MB", "256")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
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
            std::thread::sleep(Duration::from_millis(50));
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
#[ignore = "starts the whole server; run after `cargo build -p soulshale -p soulshale-fabric-layer`, see the module docs"]
fn soulshale_server_runs_fabric_mods_from_mods_dir() {
    let binary = server_binary();
    let plugin = plugin_library();
    assert!(
        binary.is_file(),
        "{} is missing: run `cargo build -p soulshale -p soulshale-fabric-layer` first",
        binary.display()
    );
    assert!(
        plugin.is_file(),
        "{} is missing: run `cargo build -p soulshale -p soulshale-fabric-layer` first",
        plugin.display()
    );

    let work = target_dir().join("fabric-e2e");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let runtime = ensure_runtime_in(
        &target_dir().join("fabric-bridge").join("runtime"),
        &manifest().unwrap(),
        &mut |line| eprintln!("{line}"),
    )
    .unwrap();
    let layer = build_layer(&target_dir().join("fabric-bridge"), &runtime).unwrap();
    let mods = build_test_mods(&target_dir().join("fabric-bridge"), &runtime, &layer).unwrap();

    // The server folder: plugin package, mods/ with the test mod, runtime cache, EULA, properties.
    let server = work.join("server");
    let plugin_dir = server.join("plugins").join("fabric");
    let mods_dir = server.join("mods");
    let runtime_cache = server.join(CACHE_DIR);
    std::fs::create_dir_all(&plugin_dir).unwrap();
    std::fs::create_dir_all(&mods_dir).unwrap();
    std::fs::create_dir_all(&runtime_cache).unwrap();
    std::fs::copy(&plugin, plugin_dir.join(plugin.file_name().unwrap())).unwrap();
    std::fs::copy(
        repo_root().join("crates/soulshale-fabric-layer/plugin.toml"),
        plugin_dir.join("plugin.toml"),
    )
    .unwrap();
    std::fs::copy(
        &layer.launcher_jar,
        plugin_dir.join("soulshale-fabric-launcher.jar"),
    )
    .unwrap();
    std::fs::copy(
        &layer.bridge_jar,
        plugin_dir.join("soulshale-fabric-bridge.jar"),
    )
    .unwrap();
    for jar in &runtime {
        std::fs::copy(jar, runtime_cache.join(jar.file_name().unwrap())).unwrap();
    }
    std::fs::copy(
        &mods.outer_jar,
        mods_dir.join("soulshale-bridge-test-1.0.0.jar"),
    )
    .unwrap();
    std::fs::write(server.join("eula.txt"), "eula=true\n").unwrap();
    std::fs::write(
        server.join("server.properties"),
        format!(
            "online-mode=false\nserver-port={}\nlevel-name=world\nview-distance=4\nsimulation-distance=4\nmotd=Fabric E2E\n",
            free_port()
        ),
    )
    .unwrap();

    let mut srv = Server::start(&server);
    assert!(
        srv.wait_for(0, "Done (", Duration::from_secs(240)),
        "server did not start:\n{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains("Loading Minecraft 1.21.1 with Fabric Loader 0.20.1"),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains("soulshale-bridge-test 1.0.0"),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains("soulshale-nested-test 1.0.0"),
        "{}",
        srv.recent(0)
    );
    assert!(
        srv.all_contains("Fabric: loaded 2 mod(s) and 5 command(s)"),
        "{}",
        srv.recent(0)
    );

    let timeout = Duration::from_secs(20);
    srv.command(
        "bridge-greet Fabric",
        "Hello from Fabric, Fabric! (sender=Server)",
        timeout,
    );
    srv.command("nested-ping", "pong from the nested mod", timeout);
    srv.command(
        "bridge-broadcast hello players",
        "[Fabric] hello players",
        timeout,
    );
    srv.command("bridge-upcall", "upcall done", timeout);
    srv.command(
        "bridge-server",
        "Server entrypoint of soulshale-bridge-test ran",
        timeout,
    );

    let from = srv.count();
    eprintln!(">>> stop");
    writeln!(srv.child.stdin.as_mut().unwrap(), "stop").unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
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
        srv.all_contains("Fabric: stopping the JVM with 2 mod(s) loaded"),
        "{}",
        srv.recent(from)
    );
}
