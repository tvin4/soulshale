//! End-to-end test of the Fabric JVM side against a real Fabric Loader 0.20.1 for 1.21.1:
//! runtime download with SHA-256 checks, building the Java bridge, starting the JVM with the
//! test mods (one with a Mixin and a nested jar), entry points, commands, events, Mixins, calls
//! in both directions and shutdown. Needs network on the first run (Maven) and a JDK 21+.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: a failed step fails it"
)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use soulshale_fabric::build::{
    build_fabric_api_test_mod, build_layer, build_test_mods, extract_jar_entry, find_java,
    repo_root,
};
use soulshale_fabric::host::{FabricHost, HostConfig};
use soulshale_fabric::runtime::{ensure_pinned_file, ensure_runtime_in, manifest};

/// Published Fabric API 0.116.19 for Minecraft 1.21.1 (umbrella jar with nested modules).
const FABRIC_API_URL: &str = "https://maven.fabricmc.net/net/fabricmc/fabric-api/fabric-api/0.116.19+1.21.1/fabric-api-0.116.19+1.21.1.jar";
const FABRIC_API_SHA256: &str = "45eaea339da225d036151f1781566fd57359679f565e4677e040e448617db86d";
const FABRIC_API_BASE_ENTRY: &str = "META-INF/jars/fabric-api-base-0.116.19.jar";
const FABRIC_API_COMMAND_ENTRY: &str = "META-INF/jars/fabric-command-api-v2-0.116.19.jar";
const FABRIC_API_COMMAND_V1_ENTRY: &str = "META-INF/jars/fabric-command-api-v1-0.116.19.jar";
const FABRIC_API_LIFECYCLE_ENTRY: &str = "META-INF/jars/fabric-lifecycle-events-v1-0.116.19.jar";
const FABRIC_API_NETWORKING_ENTRY: &str = "META-INF/jars/fabric-networking-api-v1-0.116.19.jar";

fn work_dir() -> PathBuf {
    repo_root().join("target").join("fabric-bridge")
}

fn runtime_dir() -> PathBuf {
    work_dir().join("runtime")
}

struct RunningHost {
    bridge: FabricHost,
    calls: Arc<Mutex<Vec<String>>>,
    logs: Arc<Mutex<Vec<String>>>,
}

fn start_host(server_root: &Path) -> RunningHost {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let logs = Arc::new(Mutex::new(Vec::new()));
    let calls_for_requests = Arc::clone(&calls);
    let logs_for_requests = Arc::clone(&logs);
    let requests: soulshale_fabric::RequestHandler = Arc::new(move |method, params| {
        let message = params
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        calls_for_requests
            .lock()
            .unwrap()
            .push(format!("{method}:{message}"));
        logs_for_requests
            .lock()
            .unwrap()
            .push(format!("request {method} {params}"));
        match method {
            "host.broadcast" | "host.send_player" => Ok(json!({"ok": true})),
            "host.plugin_message" => {
                calls_for_requests.lock().unwrap().push(format!(
                    "plugin_message:{}:{}:{}",
                    params.get("uuid").and_then(Value::as_str).unwrap_or(""),
                    params.get("channel").and_then(Value::as_str).unwrap_or(""),
                    params.get("hex").and_then(Value::as_str).unwrap_or("")
                ));
                Ok(json!({"ok": true}))
            }
            other => Err(format!("unsupported host method {other}")),
        }
    });
    let logs_for_log = Arc::clone(&logs);
    let logs_handler: soulshale_fabric::LogHandler = Arc::new(move |stream, line| {
        logs_for_log
            .lock()
            .unwrap()
            .push(format!("[{stream}] {line}"));
    });
    let runtime_jars = ensure_runtime_in(&runtime_dir(), &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap();
    let config = HostConfig {
        server_root: server_root.to_path_buf(),
        mods_dir: server_root.join("mods"),
        runtime_jars,
        launcher_jar: work_dir().join("soulshale-fabric-launcher.jar"),
        bridge_jar: work_dir().join("soulshale-fabric-bridge.jar"),
        java: find_java(),
        minecraft_version: "1.21.1".into(),
        java_feature_version: "21".into(),
        heap_mb: 256,
        extra_jvm_args: Vec::new(),
    };
    let host = FabricHost::start(&config, requests, logs_handler).unwrap_or_else(|e| panic!("{e}"));
    RunningHost {
        bridge: host,
        calls,
        logs,
    }
}

impl RunningHost {
    fn call(&self, method: &str, params: &Value) -> Value {
        self.bridge
            .call(method, params, Duration::from_secs(20))
            .unwrap_or_else(|e| {
                panic!(
                    "{method}: {e}\nlogs:\n{}",
                    self.logs.lock().unwrap().join("\n")
                )
            })
    }

    fn command(&self, name: &str, args: &[&str]) -> Value {
        self.call(
            "commands.execute",
            &json!({
                "name": name,
                "args": args,
                "senderName": "Tester",
                "senderUuid": "",
                "player": false
            }),
        )
    }
}

fn prepare_server() -> PathBuf {
    let server = work_dir().join("test-server");
    let _ = std::fs::remove_dir_all(&server);
    std::fs::create_dir_all(server.join("mods")).unwrap();
    server
}

#[test]
fn fabric_loader_runs_test_mods_through_the_bridge() {
    let out = work_dir();
    std::fs::create_dir_all(&out).unwrap();
    let runtime = ensure_runtime_in(&runtime_dir(), &manifest().unwrap(), &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(runtime.len(), manifest().unwrap().artifacts.len());
    for jar in &runtime {
        assert!(jar.is_file(), "{}", jar.display());
    }
    // A second call must find every jar valid and download nothing.
    let again = ensure_runtime_in(&runtime_dir(), &manifest().unwrap(), &mut |line| {
        panic!("unexpected download on the second call: {line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again, runtime);

    let layer = build_layer(&out, &runtime).unwrap_or_else(|e| panic!("{e}"));
    assert!(layer.launcher_jar.is_file());
    assert!(layer.bridge_jar.is_file());
    let mods = build_test_mods(&out, &runtime, &layer).unwrap_or_else(|e| panic!("{e}"));
    assert!(mods.outer_jar.is_file());
    assert!(mods.nested_jar.is_file());

    // The real published Fabric API base module, fetched from Maven and verified by SHA-256,
    // loaded as a mod next to a test mod that uses its EventFactory.
    let api_jar = out.join("cache").join("fabric-api-0.116.19+1.21.1.jar");
    ensure_pinned_file(FABRIC_API_URL, FABRIC_API_SHA256, &api_jar, &mut |line| {
        eprintln!("{line}");
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let api_base = out.join("fabric-api-base-0.116.19.jar");
    extract_jar_entry(&api_jar, FABRIC_API_BASE_ENTRY, &api_base).unwrap_or_else(|e| panic!("{e}"));
    let api_command = out.join("fabric-command-api-v2-0.116.19.jar");
    extract_jar_entry(&api_jar, FABRIC_API_COMMAND_ENTRY, &api_command)
        .unwrap_or_else(|e| panic!("{e}"));
    let api_command_v1 = out.join("fabric-command-api-v1-0.116.19.jar");
    extract_jar_entry(&api_jar, FABRIC_API_COMMAND_V1_ENTRY, &api_command_v1)
        .unwrap_or_else(|e| panic!("{e}"));
    let api_lifecycle = out.join("fabric-lifecycle-events-v1-0.116.19.jar");
    extract_jar_entry(&api_jar, FABRIC_API_LIFECYCLE_ENTRY, &api_lifecycle)
        .unwrap_or_else(|e| panic!("{e}"));
    let api_networking = out.join("fabric-networking-api-v1-0.116.19.jar");
    extract_jar_entry(&api_jar, FABRIC_API_NETWORKING_ENTRY, &api_networking)
        .unwrap_or_else(|e| panic!("{e}"));
    let api_test_mod = build_fabric_api_test_mod(
        &out,
        &runtime,
        &layer,
        &[
            api_base.clone(),
            api_command.clone(),
            api_command_v1.clone(),
            api_lifecycle.clone(),
            api_networking.clone(),
        ],
    )
    .unwrap_or_else(|e| panic!("{e}"));

    let server = prepare_server();
    let mods_dir = server.join("mods");
    std::fs::copy(
        &mods.outer_jar,
        mods_dir.join("soulshale-bridge-test-1.0.0.jar"),
    )
    .unwrap();
    std::fs::copy(&api_base, mods_dir.join("fabric-api-base-0.116.19.jar")).unwrap();
    std::fs::copy(
        &api_command,
        mods_dir.join("fabric-command-api-v2-0.116.19.jar"),
    )
    .unwrap();
    std::fs::copy(
        &api_command_v1,
        mods_dir.join("fabric-command-api-v1-0.116.19.jar"),
    )
    .unwrap();
    std::fs::copy(
        &api_lifecycle,
        mods_dir.join("fabric-lifecycle-events-v1-0.116.19.jar"),
    )
    .unwrap();
    std::fs::copy(
        &api_networking,
        mods_dir.join("fabric-networking-api-v1-0.116.19.jar"),
    )
    .unwrap();
    std::fs::copy(
        &api_test_mod,
        mods_dir.join("soulshale-fabric-api-test-1.0.0.jar"),
    )
    .unwrap();

    let host = start_host(&server);
    host.bridge
        .wait_ready(Duration::from_secs(45))
        .unwrap_or_else(|e| panic!("{e}"));

    // Real Fabric Loader resolved the built-in mods and both test mods.
    let info = host.call("runtime.info", &json!({}));
    assert_eq!(info["minecraft"], "1.21.1", "{info}");
    assert_eq!(info["fabricLoader"], "0.20.1", "{info}");
    let mod_ids: Vec<&str> = info["mods"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["id"].as_str())
        .collect();
    for expected in [
        "minecraft",
        "fabricloader",
        "java",
        "soulshale-bridge-test",
        "soulshale-nested-test",
        "fabric-api-base",
        "fabric-command-api-v1",
        "fabric-command-api-v2",
        "fabric-lifecycle-events-v1",
        "fabric-networking-api-v1",
        "soulshale-fabric-api-test",
    ] {
        assert!(
            mod_ids.contains(&expected),
            "{expected} missing from {mod_ids:?}"
        );
    }

    // Commands registered from `main` and `server` entry points and from the nested jar.
    let list = host.call("commands.list", &json!({}));
    let commands: Vec<(&str, &str)> = list["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["name"].as_str().unwrap(), c["mod"].as_str().unwrap()))
        .collect();
    for (name, owner) in [
        ("bridge-greet", "soulshale-bridge-test"),
        ("bridge-server", "soulshale-bridge-test"),
        ("bridge-broadcast", "soulshale-bridge-test"),
        ("bridge-upcall", "soulshale-bridge-test"),
        ("nested-ping", "soulshale-nested-test"),
    ] {
        assert!(
            commands.contains(&(name, owner)),
            "{name}/{owner} missing from {commands:?}"
        );
    }

    let reply = host.command("bridge-greet", &["Fabric"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(
        reply["message"],
        "Hello from Fabric, Fabric! (sender=Tester)"
    );
    let reply = host.command("bridge-greet", &[]);
    assert_eq!(
        reply["message"],
        "Hello from Fabric, world! (sender=Tester)"
    );
    let reply = host.command("nested-ping", &[]);
    assert_eq!(reply["message"], "pong from the nested mod");
    let reply = host.command("fabric-api-event", &[]);
    assert_eq!(
        reply["message"], "result=event+fabric+after_default",
        "{reply}"
    );
    let reply = host.command("fabric-api-command", &[]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["message"], "result=7", "{reply}");
    // The deprecated v1 command API dispatches through the v2 callback with the dedicated flag.
    let reply = host.command("fabric-api-legacy-command", &[]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["message"], "result=11", "{reply}");
    // Real fabric-networking-api-v1: the mod registered a custom payload codec and a global
    // receiver; encoding and decoding through the stub FriendlyByteBuf round-trips.
    let reply = host.command("fabric-api-networking", &[]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["message"], "payload=hello receiver=true", "{reply}");
    // The bridge lists the registered payload types/receivers and dispatches raw channel bytes
    // (VarInt length 5 + "hello") to the mod's global receiver via its codec.
    let channels = host.call("networking.channels", &json!({}));
    assert_eq!(channels["available"], true, "{channels}");
    let names: Vec<&str> = channels["types"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(names.contains(&"soulshale:probe"), "{channels}");
    let names: Vec<&str> = channels["receivers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(names.contains(&"soulshale:probe"), "{channels}");
    let received = host.call(
        "networking.receive",
        &json!({
            "channel": "soulshale:probe",
            "hex": "0568656c6c6f",
            "playerName": "Tester",
            "playerUuid": "00000000-0000-0000-0000-000000000001"
        }),
    );
    assert_eq!(received["handled"], true, "{received}");
    let reply = host.command("fabric-api-networking-received", &[]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["message"], "received=hello", "{reply}");
    // S2C: ServerPlayNetworking.send(player, payload) encodes through the PLAY S2C codec in the
    // stub network handler and reaches the Rust host as a plugin message call.
    let reply = host.command("fabric-api-networking-send", &[]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["message"], "sent", "{reply}");
    let expected =
        "plugin_message:00000000-0000-0000-0000-000000000001:soulshale:probe:0866726f6d2d6d6f64";
    assert!(
        host.calls.lock().unwrap().iter().any(|c| c == expected),
        "expected {expected}, got {:?}",
        host.calls.lock().unwrap()
    );
    // Drive the stub server through the methods the published Fabric API lifecycle mixins inject
    // into: every event must arrive through the real Mixin handlers.
    let probe = host.call("events.lifecycle_selftest", &json!({}));
    assert_eq!(probe["available"], true, "{probe}");
    assert_eq!(probe["ran"], true, "{probe}");
    let reply = host.command("fabric-api-lifecycle", &[]);
    assert_eq!(
        reply["message"],
        "events=world_load,starting,started,stopping,world_unload,stopped ticks=1/1 world_ticks=1/1",
        "{reply}"
    );
    // Published Fabric API lifecycle and tick events, dispatched by the bridge through the real
    // event invokers and observed by the test mod.
    let started = host.call("events.server_starting", &json!({}));
    assert_eq!(started["available"], true, "{started}");
    let started = host.call("events.server_started", &json!({}));
    assert_eq!(started["available"], true, "{started}");
    let loaded = host.call("events.world_load", &json!({}));
    assert_eq!(loaded["available"], true, "{loaded}");
    for _ in 0..2 {
        let tick = host.call("events.server_tick_start", &json!({}));
        assert_eq!(tick["available"], true, "{tick}");
        let tick = host.call("events.server_tick_end", &json!({}));
        assert_eq!(tick["available"], true, "{tick}");
    }
    let reply = host.command("fabric-api-lifecycle", &[]);
    assert_eq!(
        reply["message"],
        "events=world_load,starting,started,stopping,world_unload,stopped,starting,started,world_load ticks=3/3 world_ticks=3/3",
        "{reply}"
    );
    let stopping = host.call("events.server_stopping", &json!({}));
    assert_eq!(stopping["available"], true, "{stopping}");
    let stopped = host.call("events.server_stopped", &json!({}));
    assert_eq!(stopped["available"], true, "{stopped}");
    let reply = host.command("fabric-api-lifecycle", &[]);
    assert_eq!(
        reply["message"],
        "events=world_load,starting,started,stopping,world_unload,stopped,starting,started,world_load,stopping,stopped ticks=3/3 world_ticks=3/3",
        "{reply}"
    );
    let reply = host.command("bridge-server", &[]);
    assert_eq!(
        reply["message"],
        "Server entrypoint of soulshale-bridge-test ran"
    );
    let reply = host.command("bridge-broadcast", &["hello", "all"]);
    assert_eq!(reply["message"], "Broadcast sent");
    assert_eq!(reply["broadcast"], "[Fabric] hello all");
    let reply = host.command("no-such-command", &[]);
    assert_eq!(reply["ok"], false);

    // A command handler calls back into the host while the host is waiting for the command.
    let reply = host.command("bridge-upcall", &[]);
    assert_eq!(reply["message"], "upcall done", "{reply}");
    assert!(
        host.calls
            .lock()
            .unwrap()
            .contains(&"host.broadcast:upcall from the Fabric mod to Tester".to_owned()),
        "{:?}",
        host.calls.lock().unwrap()
    );

    // Player events run the mod handlers; the Mixin on PlayerJoinEvent#getJoinMessage decorates
    // the result.
    let join = host.call(
        "events.player_join",
        &json!({"name": "Alex", "uuid": "00000000-0000-0000-0000-000000000001"}),
    );
    assert_eq!(join["cancelled"], false, "{join}");
    assert_eq!(
        join["message"], "Alex joined the game (Fabric) [mixin]",
        "{join}"
    );
    let leave = host.call(
        "events.player_leave",
        &json!({"name": "Alex", "uuid": "00000000-0000-0000-0000-000000000001"}),
    );
    assert_eq!(
        leave["message"], "Alex left the game (Fabric) [mixin]",
        "{leave}"
    );

    // Latency of the bridge itself: an empty ping round trip and a full mod command round trip.
    let started = std::time::Instant::now();
    for _ in 0..200 {
        host.call("ping", &json!({}));
    }
    let ping_us = started.elapsed().as_micros() / 200;
    let started = std::time::Instant::now();
    for _ in 0..100 {
        host.command("bridge-greet", &["Bench"]);
    }
    let command_us = started.elapsed().as_micros() / 100;
    eprintln!(
        "bridge latency: ping round trip avg {ping_us} us, mod command round trip avg {command_us} us"
    );

    // A clean shutdown closes the JVM.
    host.bridge.shutdown(Duration::from_secs(10));
    let logs = host.logs.lock().unwrap().join("\n");
    assert!(
        logs.contains("Loading Minecraft 1.21.1 with Fabric Loader 0.20.1"),
        "{logs}"
    );
    assert!(
        logs.contains("PRELAUNCH_OK soulshale-bridge-test on Fabric Loader 0.20.1"),
        "{logs}"
    );
    assert!(logs.contains("soulshale-bridge-test"), "{logs}");
}
