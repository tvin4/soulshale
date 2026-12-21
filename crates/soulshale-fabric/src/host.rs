//! The bridge to the Fabric JVM process: start, the line-delimited JSON protocol, calls in
//! both directions, logs, readiness and shutdown.
//!
//! Wire format (UTF-8, one JSON object per line; documented in
//! `docs/ARCHITECTURE_JAVA_BRIDGE.md`):
//! - request: `{"id": <n>, "method": "<name>", "params": {...}}`
//! - response: `{"id": <n>, "ok": true, "result": {...}}` or `{"id": <n>, "ok": false, "error": "..."}`
//! - notification: `{"method": "<name>", "params": {...}}` (`host.log`, `runtime.ready`).
//!
//! Rust and Java both send requests; every request has an id unique on its side, so the two
//! directions never collide. A dedicated reader thread per process answers the requests the
//! JVM sends to Rust while Rust's tick thread may be waiting for a call it made to the JVM.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use soulshale_platform::thread;
use soulshale_platform::time;

/// Answers the requests the JVM sends to Rust (`host.broadcast`, `host.send_player`, ...).
///
/// Called on the bridge's reader thread. A handler must not call back into the JVM
/// synchronously ([`FabricHost::call`]): the reader thread would wait for itself. The server
/// calls the plugin API offers from any thread fit here.
pub type RequestHandler = Arc<dyn Fn(&str, &Value) -> Result<Value, String> + Send + Sync>;

/// Receives the JVM's log lines: `stream` is `out`, `err`, `info`, `warn` or `error`.
pub type LogHandler = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// How many recent log lines are kept to explain a failed start or crash.
const LOG_TAIL: usize = 80;

/// Everything needed to start the Fabric JVM for a server folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostConfig {
    /// The server folder; the JVM's working directory (Fabric's `config/` and `.fabric/` live
    /// here).
    pub server_root: PathBuf,
    /// The `mods/` folder Fabric Loader scans (`-Dfabric.modsFolder`).
    pub mods_dir: PathBuf,
    /// The runtime jars from [`crate::runtime::ensure_runtime`] (Fabric Loader and libraries).
    pub runtime_jars: Vec<PathBuf>,
    /// The launcher jar (`LoaderMain`, `SoulshaleGameProvider`), on the application class path.
    pub launcher_jar: PathBuf,
    /// The bridge jar (host, protocol, mod API, game-side classes), added to Knot's class path.
    pub bridge_jar: PathBuf,
    /// The `java` program.
    pub java: PathBuf,
    /// The Minecraft version the loader resolves against (`1.21.1`).
    pub minecraft_version: String,
    /// The Java feature release mods are resolved against (`21`).
    pub java_feature_version: String,
    /// Largest JVM heap in MiB.
    pub heap_mb: u32,
    /// Further JVM arguments (for example `-Dfabric.log.level=debug`).
    pub extra_jvm_args: Vec<String>,
}

impl HostConfig {
    /// The application class path: the runtime jars and the launcher jar. The bridge jar is
    /// deliberately absent, so Knot's class loader loads the bridge classes (Mixins need that).
    pub fn class_path(&self) -> String {
        let separator = if cfg!(windows) { ";" } else { ":" };
        let mut entries: Vec<String> = self
            .runtime_jars
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        entries.push(self.launcher_jar.display().to_string());
        entries.join(separator)
    }

    /// The JVM command line (before pipes).
    pub fn command(&self) -> Result<Command, String> {
        if self.runtime_jars.is_empty() {
            return Err("the Fabric runtime has no jars".into());
        }
        let mut command = Command::new(&self.java);
        command
            .current_dir(&self.server_root)
            .arg("-Xms16m")
            .arg(format!("-Xmx{}m", self.heap_mb.max(64)))
            .arg("-cp")
            .arg(self.class_path())
            .arg("-Dsoulshale.fabric.host=true")
            .arg(format!(
                "-Dsoulshale.fabric.bridgeDir={}",
                self.bridge_jar.display()
            ))
            .arg(format!("-Dfabric.modsFolder={}", self.mods_dir.display()))
            .arg(format!(
                "-Dsoulshale.minecraft.version={}",
                self.minecraft_version
            ))
            .arg(format!(
                "-Dsoulshale.java.version={}",
                self.java_feature_version
            ))
            .args(&self.extra_jvm_args)
            .arg("dev.soulshale.fabric.launch.LoaderMain")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(command)
    }
}

#[derive(Default)]
struct State {
    ready: bool,
    exited: Option<String>,
    log_tail: VecDeque<String>,
}

impl State {
    fn push_log(&mut self, stream: &str, line: &str) {
        if self.log_tail.len() == LOG_TAIL {
            self.log_tail.pop_front();
        }
        self.log_tail.push_back(format!("[{stream}] {line}"));
    }
}

struct Shared {
    stdin: Mutex<Option<ChildStdin>>,
    pending: Mutex<HashMap<u64, Sender<Result<Value, String>>>>,
    state: Mutex<State>,
    ready: Condvar,
}

impl Shared {
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send_line(&self, line: &str) -> Result<(), String> {
        let mut guard = Self::lock(&self.stdin);
        let Some(stdin) = guard.as_mut() else {
            return Err("the Fabric JVM's input is closed".into());
        };
        stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush())
            .map_err(|e| format!("writing to the Fabric JVM: {e}"))
    }

    fn fail_pending(&self, reason: &str) {
        let mut pending = Self::lock(&self.pending);
        for (_, sender) in pending.drain() {
            let _ = sender.send(Err(reason.to_owned()));
        }
    }

    fn mark_exited(&self, reason: &str) {
        let mut state = Self::lock(&self.state);
        if state.exited.is_none() {
            state.exited = Some(reason.to_owned());
        }
        self.ready.notify_all();
    }
}

/// A running Fabric JVM and the bridge to it.
pub struct FabricHost {
    child: Mutex<Child>,
    shared: Arc<Shared>,
    next_id: AtomicU64,
    threads: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

impl std::fmt::Debug for FabricHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FabricHost")
            .field("ready", &self.is_ready())
            .finish_non_exhaustive()
    }
}

impl FabricHost {
    /// Starts the JVM and the reader threads; the JVM is ready when [`Self::wait_ready`] says so.
    pub fn start(
        config: &HostConfig,
        requests: RequestHandler,
        logs: LogHandler,
    ) -> Result<Self, String> {
        let mut command = config.command()?;
        let mut child = command.spawn().map_err(|e| {
            format!(
                "cannot start the Fabric JVM `{}`: {e} (set [mods] java or SOULSHALE_JAVA)",
                config.java.display()
            )
        })?;
        let Some(stdin) = child.stdin.take() else {
            return Err("the Fabric JVM has no standard input".into());
        };
        let Some(stdout) = child.stdout.take() else {
            return Err("the Fabric JVM has no standard output".into());
        };
        let Some(stderr) = child.stderr.take() else {
            return Err("the Fabric JVM has no standard error".into());
        };
        let shared = Arc::new(Shared {
            stdin: Mutex::new(Some(stdin)),
            pending: Mutex::new(HashMap::new()),
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
        });
        let mut threads = Vec::new();
        {
            let shared = Arc::clone(&shared);
            let logs = Arc::clone(&logs);
            threads.push(
                thread::named("soulshale-fabric-out".to_owned())
                    .spawn(move || read_stdout(&shared, stdout, &*requests, &*logs))
                    .map_err(|e| format!("cannot start the Fabric bridge reader: {e}"))?,
            );
        }
        {
            let shared = Arc::clone(&shared);
            threads.push(
                thread::named("soulshale-fabric-err".to_owned())
                    .spawn(move || read_stderr(&shared, stderr, &*logs))
                    .map_err(|e| format!("cannot start the Fabric log reader: {e}"))?,
            );
        }
        Ok(Self {
            child: Mutex::new(child),
            shared,
            next_id: AtomicU64::new(1),
            threads: Mutex::new(threads),
        })
    }

    /// Whether the JVM has reported `runtime.ready` (mods resolved, entry points invoked).
    pub fn is_ready(&self) -> bool {
        Shared::lock(&self.shared.state).ready
    }

    /// Waits until the JVM reports readiness, it exits, or `timeout` passes.
    pub fn wait_ready(&self, timeout: Duration) -> Result<(), String> {
        let deadline = time::now() + timeout;
        let mut state = Shared::lock(&self.shared.state);
        loop {
            if state.ready {
                return Ok(());
            }
            if let Some(reason) = &state.exited {
                let tail = state
                    .log_tail
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(format!(
                    "the Fabric JVM exited before it was ready ({reason}). Last output:\n{tail}"
                ));
            }
            let Some(remaining) = deadline.checked_duration_since(time::now()) else {
                let tail = state
                    .log_tail
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(format!(
                    "the Fabric JVM did not become ready within {timeout:?}. Last output:\n{tail}"
                ));
            };
            let (guard, result) = self
                .shared
                .ready
                .wait_timeout(state, remaining)
                .unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if result.timed_out() && !state.ready && state.exited.is_none() {
                let tail = state
                    .log_tail
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(format!(
                    "the Fabric JVM did not become ready within {timeout:?}. Last output:\n{tail}"
                ));
            }
        }
    }

    /// The last log lines of the JVM (for error messages).
    pub fn recent_logs(&self) -> Vec<String> {
        Shared::lock(&self.shared.state)
            .log_tail
            .iter()
            .cloned()
            .collect()
    }

    /// Calls a method of the Java side and waits for its answer.
    pub fn call(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = mpsc::channel();
        Shared::lock(&self.shared.pending).insert(id, sender);
        let request = json!({"id": id, "method": method, "params": params});
        if let Err(error) = self.shared.send_line(&request.to_string()) {
            Shared::lock(&self.shared.pending).remove(&id);
            return Err(error);
        }
        match receiver.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                Shared::lock(&self.shared.pending).remove(&id);
                Err(format!(
                    "bridge call `{method}` timed out after {timeout:?}"
                ))
            }
            Err(RecvTimeoutError::Disconnected) => {
                Err(format!("bridge call `{method}`: the Fabric JVM is gone"))
            }
        }
    }

    /// Sends a notification (no answer).
    pub fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let message = json!({"method": method, "params": params});
        self.shared.send_line(&message.to_string())
    }

    /// Asks the JVM to stop, closes its input, waits for it and kills it if it hangs.
    pub fn shutdown(&self, timeout: Duration) {
        let _ = self.call("shutdown", json!({}), timeout.min(Duration::from_secs(3)));
        Shared::lock(&self.shared.stdin).take();
        self.shared
            .fail_pending("the Fabric bridge is shutting down");
        let deadline = time::now() + timeout;
        loop {
            let exited = match Shared::lock(&self.child).try_wait() {
                Ok(Some(_)) => true,
                Ok(None) => false,
                Err(_) => true,
            };
            if exited {
                break;
            }
            if time::now() >= deadline {
                let _ = Shared::lock(&self.child).kill();
                let _ = Shared::lock(&self.child).wait();
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let threads = std::mem::take(&mut *Shared::lock(&self.threads));
        for join in threads {
            let _ = join.join();
        }
    }
}

impl Drop for FabricHost {
    fn drop(&mut self) {
        let already_stopped = Shared::lock(&self.shared.state).exited.is_some()
            && Shared::lock(&self.threads).is_empty();
        if !already_stopped {
            self.shutdown(Duration::from_secs(3));
        }
    }
}

fn read_stdout(
    shared: &Shared,
    stdout: ChildStdout,
    requests: &dyn Fn(&str, &Value) -> Result<Value, String>,
    logs: &dyn Fn(&str, &str),
) {
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(message) = serde_json::from_str::<Value>(trimmed) else {
                    logs("out", trimmed);
                    Shared::lock(&shared.state).push_log("out", trimmed);
                    continue;
                };
                let id = message.get("id").and_then(Value::as_u64);
                let method = message.get("method").and_then(Value::as_str);
                match (id, method) {
                    (Some(id), None) => complete_response(shared, id, &message),
                    (Some(id), Some(method)) => {
                        let params = message.get("params").cloned().unwrap_or(Value::Null);
                        let reply = match requests(method, &params) {
                            Ok(result) => json!({"id": id, "ok": true, "result": result}),
                            Err(error) => json!({"id": id, "ok": false, "error": error}),
                        };
                        if let Err(error) = shared.send_line(&reply.to_string()) {
                            logs("error", &error);
                        }
                    }
                    (None, Some("host.log")) => {
                        let params = message.get("params");
                        let stream = params
                            .and_then(|p| p.get("stream"))
                            .and_then(Value::as_str)
                            .unwrap_or("out");
                        let text = params
                            .and_then(|p| p.get("line"))
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let stream = match stream {
                            "err" | "error" | "warn" | "info" => stream,
                            _ => "out",
                        };
                        logs(stream, text);
                        Shared::lock(&shared.state).push_log(stream, text);
                    }
                    (None, Some("runtime.ready")) => {
                        let mut state = Shared::lock(&shared.state);
                        state.ready = true;
                        shared.ready.notify_all();
                    }
                    (None, Some(_)) | (None, None) => {}
                }
            }
            Err(_) => break,
        }
    }
    shared.fail_pending("the Fabric JVM closed the bridge");
    shared.mark_exited("the bridge input closed");
}

fn complete_response(shared: &Shared, id: u64, message: &Value) {
    let sender = Shared::lock(&shared.pending).remove(&id);
    if let Some(sender) = sender {
        let result = if message.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            Ok(message.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(message
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown bridge error")
                .to_owned())
        };
        let _ = sender.send(result);
    }
}

fn read_stderr(shared: &Shared, stderr: ChildStderr, logs: &dyn Fn(&str, &str)) {
    let reader = BufReader::new(stderr);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        logs("err", &line);
        Shared::lock(&shared.state).push_log("err", &line);
    }
}

/// A deadline helper for callers that wait for several calls in a row.
pub fn remaining(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(time::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_path_keeps_the_bridge_jar_out_of_the_application_class_path() {
        let config = HostConfig {
            server_root: PathBuf::from("/srv"),
            mods_dir: PathBuf::from("/srv/mods"),
            runtime_jars: vec![
                PathBuf::from("/rt/loader.jar"),
                PathBuf::from("/rt/mixin.jar"),
            ],
            launcher_jar: PathBuf::from("/bridge/launcher.jar"),
            bridge_jar: PathBuf::from("/bridge/bridge.jar"),
            java: PathBuf::from("java"),
            minecraft_version: "1.21.1".into(),
            java_feature_version: "21".into(),
            heap_mb: 512,
            extra_jvm_args: Vec::new(),
        };
        let path = config.class_path();
        assert!(path.contains("loader.jar"));
        assert!(path.contains("launcher.jar"));
        assert!(!path.contains("bridge.jar"));
        let command = config.command().unwrap_or_else(|e| panic!("{e}"));
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|a| a == "-Dsoulshale.fabric.host=true"));
        assert!(
            args.iter()
                .any(|a| a == "-Dsoulshale.fabric.bridgeDir=/bridge/bridge.jar")
        );
        assert!(args.iter().any(|a| a == "-Dfabric.modsFolder=/srv/mods"));
        assert_eq!(
            args.last().map(String::as_str),
            Some("dev.soulshale.fabric.launch.LoaderMain")
        );
    }
}
