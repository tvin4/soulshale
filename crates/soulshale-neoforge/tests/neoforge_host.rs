//! End-to-end test of the NeoForge prototype: pinned NeoForge/FML/bus runtime download with
//! SHA-256 checks, `neoforge.mods.toml` resolution, building the Java host and a test mod against
//! the real NeoForge annotations/event bus, and loading the mod in a JVM where its `@Mod`
//! constructor receives the real `IEventBus` and its `@EventBusSubscriber` listener runs.
//! Needs network on the first run (Maven) and a JDK 21+.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use soulshale_neoforge::build::{build_host, build_test_mod, find_java, repo_root, write_jar};
use soulshale_neoforge::resolve::resolve_server;
use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};

static SERIAL: Mutex<()> = Mutex::new(());

fn work_dir() -> PathBuf {
    repo_root().join("target").join("neoforge-prototype")
}

fn class_path(entries: &[PathBuf]) -> String {
    entries
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(if cfg!(windows) { ";" } else { ":" })
}

struct Host {
    child: std::process::Child,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Host {
    fn start(server_root: &Path, runtime: &[PathBuf], host_jar: &Path, args: &[String]) -> Self {
        let mut cp = runtime.to_vec();
        cp.push(host_jar.to_path_buf());
        let child = Command::new(find_java())
            .args([
                "--add-opens=java.base/java.lang.invoke=ALL-UNNAMED",
                "--add-opens=java.base/java.lang=ALL-UNNAMED",
                "--add-opens=java.base/java.util=ALL-UNNAMED",
                "--add-opens=java.base/java.nio=ALL-UNNAMED",
                "--add-opens=java.base/sun.nio.ch=ALL-UNNAMED",
                "--add-opens=java.base/java.lang.reflect=ALL-UNNAMED",
            ])
            .arg("-cp")
            .arg(class_path(&cp))
            .arg("dev.soulshale.neoforge.host.NeoForgeHost")
            .arg("--mods-dir")
            .arg(server_root.join("mods"))
            .args(args)
            .current_dir(server_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start the NeoForge host JVM: {e}"));
        let lines = Arc::new(Mutex::new(Vec::new()));
        let mut child = child;
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        for (stream, prefix) in [
            (Box::new(stdout) as Box<dyn std::io::Read + Send>, ""),
            (Box::new(stderr) as Box<dyn std::io::Read + Send>, "[err] "),
        ] {
            let lines = Arc::clone(&lines);
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    eprintln!("{prefix}{line}");
                    lines.lock().unwrap().push(line);
                }
            });
        }
        Self { child, lines }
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

    fn send(&mut self, line: &str) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{line}").unwrap();
        stdin.flush().unwrap();
    }

    fn dump(&self) -> String {
        self.lines.lock().unwrap().join("\n")
    }
}

fn extract_test_mod(work: &Path, runtime: &[PathBuf]) -> (PathBuf, PathBuf) {
    let host_jar = build_host(work, runtime).unwrap_or_else(|e| panic!("{e}"));
    assert!(host_jar.is_file());
    let test_mod = build_test_mod(work, runtime, &host_jar).unwrap_or_else(|e| panic!("{e}"));
    assert!(test_mod.is_file());
    (host_jar, test_mod)
}

#[test]
fn neoforge_resolver_downloads_pinned_runtime_and_rejects_missing_deps() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let work = work_dir();
    std::fs::create_dir_all(&work).unwrap();
    let runtime_dir = work.join("runtime");
    let runtime = ensure_runtime_in(&runtime_dir, &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(runtime.len(), manifest().unwrap().artifacts.len());
    for jar in &runtime {
        assert!(jar.is_file(), "{}", jar.display());
    }
    let again = ensure_runtime_in(&runtime_dir, &manifest().unwrap(), &mut |line| {
        panic!("unexpected download on the second call: {line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again, runtime);

    // A descriptor-only jar with a required dependency that is not present must be reported.
    let bad_dir = work.join("bad-mods");
    let _ = std::fs::remove_dir_all(&bad_dir);
    std::fs::create_dir_all(&bad_dir).unwrap();
    let descriptor = r#"
modLoader="javafml"
loaderVersion="[4,)"
license="MIT"

[[mods]]
modId="brokenmod"
version="1.0.0"

[[dependencies.brokenmod]]
modId="neoforge"
type="required"
versionRange="[21.1.0,)"

[[dependencies.brokenmod]]
modId="minecraft"
type="required"
versionRange="[1.21.1,1.21.2)"

[[dependencies.brokenmod]]
modId="othermod"
type="required"
versionRange="[2.0,)"
"#;
    write_jar(
        &bad_dir.join("broken.jar"),
        &[(
            "META-INF/neoforge.mods.toml".to_owned(),
            descriptor.as_bytes().to_vec(),
        )],
    )
    .unwrap();
    let bad_root = work.join("bad-root");
    let _ = std::fs::remove_dir_all(&bad_root);
    std::fs::create_dir_all(bad_root.join("mods")).unwrap();
    std::fs::copy(
        bad_dir.join("broken.jar"),
        bad_root.join("mods").join("broken.jar"),
    )
    .unwrap();
    let errors = resolve_server(&bad_root).unwrap_err();
    let text = errors.join("\n");
    assert!(text.contains("missing dependency `othermod`"), "{text}");
}

#[test]
fn neoforge_host_injects_real_event_bus_and_dispatches_events() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let work = work_dir();
    std::fs::create_dir_all(&work).unwrap();
    let runtime = ensure_runtime_in(&work.join("runtime"), &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let (host_jar, test_mod) = extract_test_mod(&work, &runtime);

    let server = work.join("server");
    let _ = std::fs::remove_dir_all(&server);
    let mods_dir = server.join("mods");
    std::fs::create_dir_all(&mods_dir).unwrap();
    std::fs::copy(
        &test_mod,
        mods_dir.join("soulshale_neoforge_test-1.0.0.jar"),
    )
    .unwrap();
    // A non-NeoForge jar is skipped (here an old Forge descriptor) instead of breaking the scan.
    write_jar(
        &mods_dir.join("legacy-forge.jar"),
        &[(
            "META-INF/mods.toml".to_owned(),
            b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"legacy\"\n".to_vec(),
        )],
    )
    .unwrap();

    let resolution = resolve_server(&server).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(resolution.mods.len(), 1, "{resolution:?}");
    assert_eq!(resolution.mods[0].mod_id, "soulshale_neoforge_test");
    assert_eq!(resolution.mods[0].version, "1.0.0");
    assert_eq!(
        resolution.mods[0].display_name,
        "Soulshale NeoForge Test Mod"
    );
    assert_eq!(resolution.skipped.len(), 1, "{:?}", resolution.skipped);
    assert!(resolution.skipped[0].contains("legacy-forge.jar"));

    let mut host = Host::start(&server, &runtime, &host_jar, &resolution.host_args());
    let ready = host.wait_for(0, "@@ READY", Duration::from_secs(60));
    assert!(ready, "host did not become ready:\n{}", host.dump());
    let ready_line = host
        .lines
        .lock()
        .unwrap()
        .iter()
        .find(|line| line.starts_with("@@ READY"))
        .cloned()
        .unwrap_or_default();
    assert!(
        ready_line
            .contains("soulshale_neoforge_test@1.0.0:dev.soulshale.neoforgertest.NeoForgeTestMod"),
        "{ready_line}"
    );
    assert!(ready_line.contains("fml=1"), "{ready_line}");
    assert!(
        host.dump().contains(
            "FML discovered 1 mod(s): soulshale_neoforge_test 1.0.0 (Soulshale NeoForge Test Mod)"
        ),
        "{}",
        host.dump()
    );

    // Post a custom event on the real NeoForge EventBus: the constructor lambda (registered with
    // the injected IEventBus) and the @EventBusSubscriber static listener both append to it.
    let from = host.lines.lock().unwrap().len();
    host.send("post dev.soulshale.neoforgertest.ProbeEvent hello");
    assert!(
        host.wait_for(
            from,
            "@@ POST hello+lambda+subscriber",
            Duration::from_secs(20)
        ),
        "unexpected post reply:\n{}",
        host.dump()
    );

    host.send("shutdown");
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = host.child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = host.child.kill();
            panic!("host did not stop:\n{}", host.dump());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        status.success(),
        "host exited with {status}:\n{}",
        host.dump()
    );
    assert!(host.dump().contains("@@ BYE"), "{}", host.dump());
}
