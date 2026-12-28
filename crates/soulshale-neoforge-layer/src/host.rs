//! Sidecar JVM process of the NeoForge layer prototype: starts `NeoForgeHost` with the pinned
//! runtime and the resolved mods, waits for `@@ READY` and sends `post` / `shutdown` commands.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_platform::process::{Child, ChildStdin, Command, Stdio};

/// A log sink for the JVM's stderr lines.
pub type LogHandler = Arc<dyn Fn(&str) + Send + Sync>;

/// How to start the NeoForge host JVM.
#[derive(Clone)]
pub struct HostConfig {
    /// The `java` program.
    pub java: PathBuf,
    /// Working directory of the JVM.
    pub server_root: PathBuf,
    /// The `mods/` folder handed to FML mod discovery.
    pub mods_dir: PathBuf,
    /// Pinned NeoForge/ASM/etc. jars, in class path order.
    pub runtime_jars: Vec<PathBuf>,
    /// The compiled NeoForge host jar.
    pub host_jar: PathBuf,
    /// `--mod <jar>|<modId>|<version>` arguments from the resolver.
    pub mod_args: Vec<String>,
    /// Largest heap in MiB.
    pub heap_mb: u32,
    /// Receives stderr lines of the host.
    pub logs: LogHandler,
}

/// Running NeoForge host JVM with its line protocol.
pub struct NeoForgeHostProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Option<String>>,
    ready: String,
}

fn class_path(entries: &[PathBuf]) -> String {
    entries
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(if cfg!(windows) { ";" } else { ":" })
}

impl NeoForgeHostProcess {
    /// Starts the JVM and waits until the host reports `@@ READY` (or fails).
    pub fn start(config: &HostConfig, timeout: Duration) -> Result<Self, String> {
        let mut cp = config.runtime_jars.clone();
        cp.push(config.host_jar.clone());
        let mut command = Command::new(&config.java);
        command
            .current_dir(&config.server_root)
            .arg("-Xms16m")
            .arg(format!("-Xmx{}m", config.heap_mb.max(64)))
            // SecureJarHandler (FML's mod file scanner) needs these opens on Java 21.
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
            .arg(&config.mods_dir)
            .args(&config.mod_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| {
            format!(
                "cannot start the NeoForge JVM `{}`: {e}",
                config.java.display()
            )
        })?;
        let Some(stdin) = child.stdin.take() else {
            return Err("the NeoForge JVM has no standard input".into());
        };
        let Some(stdout) = child.stdout.take() else {
            return Err("the NeoForge JVM has no standard output".into());
        };
        let Some(stderr) = child.stderr.take() else {
            return Err("the NeoForge JVM has no standard error".into());
        };
        let logs = Arc::clone(&config.logs);
        std::thread::Builder::new()
            .name("soulshale-neoforge-log".into())
            .spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    logs(&line);
                }
            })
            .map_err(|e| format!("cannot start the NeoForge log reader: {e}"))?;
        let (sender, lines) = mpsc::channel::<Option<String>>();
        std::thread::Builder::new()
            .name("soulshale-neoforge-out".into())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if sender.send(Some(line)).is_err() {
                        return;
                    }
                }
                let _ = sender.send(None);
            })
            .map_err(|e| format!("cannot start the NeoForge output reader: {e}"))?;
        let mut host = Self {
            child,
            stdin: Some(stdin),
            lines,
            ready: String::new(),
        };
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!(
                    "the NeoForge host JVM did not report ready within {}s",
                    timeout.as_secs()
                ));
            }
            match host.lines.recv_timeout(remaining) {
                Ok(Some(line)) if line.starts_with("@@ READY") => {
                    host.ready = line;
                    return Ok(host);
                }
                Ok(Some(line)) if line.starts_with("@@ ERROR") => {
                    return Err(format!(
                        "NeoForge host: {}",
                        line.trim_start_matches("@@ ERROR ")
                    ));
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                    return Err("the NeoForge host JVM ended before it was ready".into());
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "the NeoForge host JVM did not report ready within {}s",
                        timeout.as_secs()
                    ));
                }
            }
        }
    }

    /// The `@@ READY mods=...` line reported by the host.
    #[allow(dead_code)]
    pub fn ready_line(&self) -> &str {
        &self.ready
    }

    /// Posts `event_class` with `arg` on the real NeoForge event bus and returns the event's
    /// value after listeners ran.
    pub fn post(&mut self, event_class: &str, arg: &str) -> Result<String, String> {
        self.send(&format!("post {event_class} {arg}"))?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!("posting {event_class} timed out"));
            }
            match self.lines.recv_timeout(remaining) {
                Ok(Some(line)) if line.starts_with("@@ POST ") => {
                    return Ok(line.trim_start_matches("@@ POST ").to_owned());
                }
                Ok(Some(line)) if line.starts_with("@@ ERROR ") => {
                    return Err(line.trim_start_matches("@@ ERROR ").to_owned());
                }
                Ok(Some(_)) => {}
                Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                    return Err("the NeoForge host JVM ended".into());
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("posting {event_class} timed out"));
                }
            }
        }
    }

    fn send(&mut self, line: &str) -> Result<(), String> {
        let Some(stdin) = self.stdin.as_mut() else {
            return Err("the NeoForge JVM's input is closed".into());
        };
        stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush())
            .map_err(|e| format!("writing to the NeoForge JVM: {e}"))
    }

    /// Asks the host to shut down, waits for `@@ BYE` and the process exit (killing it on timeout).
    pub fn shutdown(mut self, timeout: Duration) -> Result<(), String> {
        let _ = self.send("shutdown");
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return Err("the NeoForge host JVM did not exit in time".into());
            }
            match self.lines.recv_timeout(remaining) {
                Ok(Some(line)) if line.starts_with("@@ BYE") => break,
                Ok(Some(_)) => {}
                Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    if status.success() {
                        return Ok(());
                    }
                    return Err(format!("the NeoForge host JVM exited with {status}"));
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = self.child.kill();
                        let _ = self.child.wait();
                        return Err("the NeoForge host JVM did not exit in time".into());
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => return Err(format!("waiting for the NeoForge host JVM: {e}")),
            }
        }
    }
}

impl Drop for NeoForgeHostProcess {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soulshale_neoforge::build::{build_host, build_test_mod, find_java, repo_root, write_jar};
    use soulshale_neoforge::resolve::resolve_in;
    use soulshale_neoforge::runtime::{ensure_runtime_in, manifest};

    #[test]
    fn host_process_loads_a_mod_and_posts_events() {
        let work = repo_root().join("target").join("neoforge-layer-test");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        let runtime = ensure_runtime_in(&work.join("runtime"), &manifest().unwrap(), &mut |line| {
            eprintln!("{line}");
        })
        .unwrap_or_else(|e| panic!("{e}"));
        let host_jar = build_host(&work, &runtime).unwrap_or_else(|e| panic!("{e}"));
        let test_mod = build_test_mod(&work, &runtime, &host_jar).unwrap_or_else(|e| panic!("{e}"));
        let server = work.join("server");
        let mods = server.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::copy(&test_mod, mods.join("soulshale_neoforge_test-1.0.0.jar")).unwrap();
        write_jar(
            &mods.join("legacy-forge.jar"),
            &[(
                "META-INF/mods.toml".to_owned(),
                b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"legacy\"\n".to_vec(),
            )],
        )
        .unwrap();
        let resolution = resolve_in(&mods).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(resolution.mods.len(), 1);
        assert_eq!(resolution.skipped.len(), 1);
        let logs: LogHandler = Arc::new(|line: &str| eprintln!("[host] {line}"));
        let config = HostConfig {
            java: find_java(),
            server_root: server.clone(),
            mods_dir: server.join("mods"),
            runtime_jars: runtime,
            host_jar,
            mod_args: resolution.host_args(),
            heap_mb: 256,
            logs,
        };
        let mut host =
            NeoForgeHostProcess::start(&config, Duration::from_secs(60)).unwrap_or_else(|e| {
                panic!("{e}");
            });
        assert!(
            host.ready_line().contains(
                "soulshale_neoforge_test@1.0.0:dev.soulshale.neoforgertest.NeoForgeTestMod"
            ),
            "{}",
            host.ready_line()
        );
        let value = host
            .post("dev.soulshale.neoforgertest.ProbeEvent", "hello")
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(value, "hello+lambda+subscriber");
        host.shutdown(Duration::from_secs(10))
            .unwrap_or_else(|e| panic!("{e}"));
    }
}
