# Java Bridge architecture (Fabric / Java mods)

This document describes how Soulshale runs Java mods while the Rust core keeps ownership of the
game. It explains the alternatives that were evaluated, the chosen architecture, the bridge
protocol, the threading and lifecycle rules, what is real today and what is not built yet.

Status of the implementation in this fork: **prototype with a working vertical slice** (Fabric
Loader 0.20.1 for Minecraft 1.21.1 bootstraps through the bridge, resolves mods, invokes entry
points, applies Mixin transformations, registers commands in the Rust server and forwards player
join/leave events; calls from mods back into the server work). It is **not** full Fabric API or
`net.minecraft` compatibility yet. See [MOD_COMPATIBILITY.md](MOD_COMPATIBILITY.md) for the exact
support matrix and [MOD_SUPPORT.md](MOD_SUPPORT.md) for the operator and mod-author view.

## 1. What a Fabric mod needs

Fabric mods are ordinary JVM bytecode jars with a `fabric.mod.json` descriptor. Running real
mods means satisfying **Fabric Loader** (not a lookalike):

- discovery of jars in `mods/` and of nested jars (`jars` entries),
- `fabric.mod.json` validation, dependency and conflict resolution against the built-in mods
  `minecraft`, `fabricloader` and `java`,
- entry points (`preLaunch`, `main`, `server`, client entry points skipped on a server),
- **Mixin**: mods transform game classes at class-load time (`@Mixin`, `@Inject`, `@Redirect`, ...)
  through SpongePowered Mixin, which is bundled with Fabric Loader,
- access wideners and class tweakers.

Fabric Loader is driven by a *game provider* (`net.fabricmc.loader.impl.game.GameProvider`). By
default its `MinecraftGameProvider` locates Mojang's server jar, remaps it and launches
`net.minecraft.server.Main`. In a Rust server none of that exists, so the fork supplies
`dev.soulshale.fabric.launch.SoulshaleGameProvider`: it contributes the built-in mods
(`minecraft 1.21.1`, `java 21`), hands Fabric Loader a *bridge game class path* and launches the
Soulshale bridge host instead of Minecraft. Fabric Loader, Mixin, MixinExtras, ASM and the
intermediary mappings are unmodified upstream artifacts, pinned by URL and SHA-256 in
`java/fabric-bridge/runtime/fabric-runtime.toml`.

The classes mods compile against (`dev.soulshale.fabric.api.*` today) are loaded by Fabric's
`KnotClassLoader`, not by the JVM's application class loader. That is deliberate and required:
Mixin only transforms classes loaded by Knot. With the bridge jar on the application class path
the JVM's parent-first delegation loads the bridge classes untransformed and `@Mixin` silently
does nothing; the prototype confirmed this (the test Mixin only fired after the bridge classes
were moved off the application class path and registered with `FabricLauncher.addToClassPath`
from the game provider's `unlockClassPath`).

## 2. Alternatives evaluated

| Option | Fabric/Mixin compatibility | Performance | RAM | Rust coupling | Complexity | Main problem |
|---|---|---|---|---|---|---|
| A. JVM in-process via JNI (like the Open Bukkit Layer) | Full: the JVM runs in the server process | Best: JNI calls ~50–100 ns | One heap inside the Soulshale process | Direct JNI upcalls; shared address space | High: `unsafe` JNI, signal handlers, JVM crash kills the server | HotSpot allows **one JVM per process**. The Open Bukkit Layer already creates one for Paper/Spigot plugins; a second in-process JVM for Fabric cannot exist. Crashes and OOM in mod code take the whole server down; a hung mod blocks JNI calls. |
| B. Dedicated JVM process + IPC (**chosen**) | Full: real Fabric Loader and Mixin run unmodified in that JVM | Good: pipe round trip ~0.1–1 ms per call; tick thread only waits when a mod event/command runs | JVM heap is bounded by `-Xmx`; separate from the Rust core | Versioned JSON protocol, no `unsafe` | Moderate | Data crosses a process boundary (serialisation); the Java side only knows the API we implement (see section 8). |
| C. JNI without hosting the JVM (Rust in-process, Java through JNI calls) | Same as A | Same as A | Same as A | Same as A | Same as A | Same one-JVM-per-process limit and crash coupling as A. |
| D. Java-compatible API layer on the Rust core | Orthogonal: needed for A, B and C alike | — | — | — | Large | Writing the API surface mods use. It does not decide where the JVM runs. |
| E. Sidecar real Minecraft/Paper server | Full | Poor: two servers, duplicated world state | Highest (Paper alone is >1 GiB idle) | None: Rust would no longer be the game server | Low | Violates the core requirement: Rust must own the tick, worlds, entities and networking. Rejected. |

**Decision: B — a dedicated JVM process** started by the Rust core only when server-side `mods/`
exist. Reasons, in order:

1. **Coexistence with the Open Bukkit Layer.** That layer already hosts a JVM inside the Soulshale
   process for Paper/Spigot plugins. A sidecar JVM for Fabric does not conflict with it.
2. **Isolation.** A mod that crashes the JVM (native library, OOM, `System.exit`) ends the sidecar
   process, not the Rust server. The bridge reports failed calls with clear errors; the world
   keeps running. (Automatic restart of a crashed sidecar is not implemented yet.)
3. **Resource bounds.** `-Xmx` bounds the mod heap, `-Xms16m` keeps idle cost small, and call
   timeouts bound how long a command or event may wait.
4. **No `unsafe`, no signal-handler fights.** The protocol is plain pipes; HotSpot's signal
   handlers never touch the Rust process.
5. **Fabric Loader runs untouched**, exactly as upstream ships it, which is the only realistic
   path to real mod compatibility.

Costs accepted: a serialised boundary (every call is JSON; latency measured below), two processes'
debugging, and no shared memory (large transfers are not possible yet).

## 3. Components

```
┌────────────────────────────── Soulshale process (Rust) ───────────────────────────────┐
│ soulshale-server ── plugin host (C ABI) ── plugins/fabric/soulshale_fabric_layer.dll    │
│                                                   │                                     │
│   commands / events ◄── soulshale-fabric-layer ──►│ soulshale-fabric (FabricHost)       │
│   plugin API             (soulshale-mods resolve, │  reader thread, pending calls,      │
│   broadcast, send, ...    command + event glue)   │  request handler for JVM upcalls,  │
│                                                   │  log forwarding, timeouts           │
│   mods/ ── soulshale-mods: jars, fabric.mod.json, │                                     │
│            nested jars, dependency resolution     │                                     │
└───────────────────────────────────────────────────┼─────────────────────────────────────┘
                                       stdin (Rust→JVM) │ stdout (JVM→Rust)  [JSON lines]
┌───────────────────────────────────────────────────┼─────────────────────────────────────┐
│ Fabric JVM process (Java 21+, -Xmx<mods.heap>)     ▼                                     │
│  application class path: fabric-loader, sponge-mixin, asm*, intermediary, launcher jar  │
│  dev.soulshale.fabric.launch.LoaderMain → ProtocolOut (log capture) → Knot.launch       │
│  SoulshaleGameProvider (game provider) → KnotClassLoader loads the bridge jar:          │
│    FabricHost (entrypoints, bridge server) · BridgeServer/BridgeRuntime · mod API ·     │
│    mods: soulshale-bridge-test (Mixin!), soulshale-nested-test (nested jar)             │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

| Piece | Where | Role |
|---|---|---|
| `soulshale-mods` | `crates/soulshale-mods` | Pure Rust: `fabric.mod.json` parsing/validation, Fabric-style `Version`/`VersionPredicate`, jar classification (Fabric / NeoForge / Forge / Bukkit / unknown), nested jars with size/depth limits, dependency/conflict resolution with load order, SHA-256 pins. No game state, no Java. |
| `soulshale-fabric` | `crates/soulshale-fabric` | Pinned runtime manifest and verified downloads; `HostConfig`/`FabricHost` (spawn, reader threads, calls, notifications, readiness, shutdown); `build` module that compiles `java/fabric-bridge` with `javac` into the launcher and bridge jars and the test mods (no Gradle/Maven). |
| `soulshale-fabric-layer` | `crates/soulshale-fabric-layer` | Soulshale plugin (`plugin.toml`, id `fabric`): resolves `mods/`, starts the host only when server-side mods exist, registers mod commands with `load.command`, forwards `PlayerJoin`/`PlayerLeave`, answers host calls through the plugin API, shuts the JVM down in `disable`. |
| `java/fabric-bridge` | `java/fabric-bridge` | Java side: game provider + launcher (`launch`), log capture (`ProtocolOut`), bridge (`host`, `bridge`), mod API (`api`), two test mods (`testmods/bridge-test`, `testmods/nested-test`), pinned runtime manifest (`runtime/fabric-runtime.toml`). |

The core crates follow Soulshale's rules: `#![forbid(unsafe_code)]`, OS access only through
`soulshale-platform`, crate layers recorded in `xtask/src/layer_check.rs` and in the architecture
guide's crate table.

## 4. Process layout and class loaders

- **Application class path** (`java -cp ...`): runtime jars + `soulshale-fabric-launcher.jar`
  (`LoaderMain`, `ProtocolOut`, `SoulshaleGameProvider`, service file
  `META-INF/services/net.fabricmc.loader.impl.game.GameProvider`).
- **Launcher** (`LoaderMain.main`): installs `ProtocolOut` (so all `System.out`/`System.err` lines
  become `host.log` notifications and can never corrupt a protocol line) and calls
  `Knot.launch(args, EnvType.SERVER)`.
- **Knot** creates `KnotClassLoader`, loads Fabric Loader, discovers mods (Fabric's own
  `DirectoryModCandidateFinder` on `-Dfabric.modsFolder=<mods_dir>`, which the host sets) and
  resolves them a second time inside Fabric Loader. The Rust resolver is the pre-flight check
  with clearer server-side errors and pins; Fabric Loader stays authoritative at runtime.
- **`SoulshaleGameProvider.unlockClassPath`** adds `-Dsoulshale.fabric.bridgeDir=<bridge jar>`
  to Knot's class path, so the bridge host, protocol, mod API and the classes Mixins target are
  loaded by Knot and transformed.
- **`SoulshaleGameProvider.launch`** loads `dev.soulshale.fabric.host.FabricHost` through Knot
  and calls `main`.
- **`FabricHost`** invokes the `main` (`ModInitializer`) and `server`
  (`DedicatedServerModInitializer`) entry points of every mod (pre-launch entry points are invoked
  by Fabric Loader during `Knot.init`), then starts `BridgeServer` and sends `runtime.ready`.
- **Working directory** of the JVM is the server folder; Fabric's `config/` and `.fabric/`
  (processed-mod cache) are created there, `mods/` is the mods folder.

## 5. Protocol (revision 1)

UTF-8, one JSON object per line over the JVM's standard input/output. The JVM's raw standard
error (JVM warnings, native crashes) is read by Rust as raw log lines.

| Direction | Shape | Meaning |
|---|---|---|
| both | `{"id": <n>, "method": "<name>", "params": {...}}` | request; ids are unique per sender |
| both | `{"id": <n>, "ok": true, "result": {...}}` | response |
| both | `{"id": <n>, "ok": false, "error": "..."}` | failed response |
| JVM → Rust | `{"method": "host.log", "params": {"stream": "out"\|"err"\|"info"\|"warn"\|"error", "line": "..."}}` | notification (log line) |
| JVM → Rust | `{"method": "runtime.ready", "params": {"mods": [...]}}` | notification: entry points ran, bridge is serving |

Requests from Rust to the JVM:

| Method | Params | Result |
|---|---|---|
| `ping` | `{}` | `{"pong": true, "protocol": 1}` |
| `runtime.info`, `mods.list` | `{}` | `{"protocol", "minecraft", "fabricLoader", "mods": [{"id","version","name","type","environment"}], "commands": [...]}` |
| `commands.list` | `{}` | `{"commands": [{"name","description","mod"}]}` |
| `commands.execute` | `{"name", "args": [..], "senderName", "senderUuid", "player": bool}` | `{"ok": bool, "message": "...", "broadcast": "..." \| null}` |
| `events.player_join` | `{"name", "uuid"}` | `{"cancelled": bool, "message": "..." \| null, "defaultMessage": "..."}` (`message` null = keep the server's default) |
| `events.player_leave` | `{"name", "uuid"}` | same as `player_join` |
| `events.server_starting`, `events.server_started`, `events.server_stopping`, `events.server_stopped` | `{}` | `{"available": bool}` — fires the published Fabric API `ServerLifecycleEvents` event when `fabric-lifecycle-events-v1` is loaded |
| `events.server_tick_start`, `events.server_tick_end` | `{}` | `{"available": bool}` — fires Fabric API `ServerTickEvents` start/end for the server and the stub overworld |
| `events.world_load`, `events.world_unload` | `{}` | `{"available": bool}` — fires Fabric API `ServerWorldEvents` load/unload |
| `events.lifecycle_selftest` | `{}` | `{"available": bool, "ran": bool}` — runs the stub `MinecraftServer`/`ServerLevel` methods through the Fabric API lifecycle mixin injections (test hook) |
| `networking.channels` | `{}` | `{"available": bool, "types": ["ns:path", ...], "receivers": ["ns:path", ...]}` — play C2S payload types registered in `PayloadTypeRegistry` and channels with a `ServerPlayNetworking` global receiver |
| `networking.receive` | `{"channel", "hex", "playerName", "playerUuid"}` | `{"handled": bool, "payload": "..."}` — decodes raw channel bytes with the registered payload codec and calls the global receiver |
| `shutdown` | `{}` | `{"stopped": true}`; Rust then closes the JVM's stdin and waits for exit (kills after the timeout) |

Requests from the JVM to Rust (answered by the in-server plugin on the reader thread):

| Method | Params | Rust action |
|---|---|---|
| `host.broadcast` | `{"message"}` | `soulshale_plugin::server::broadcast(Text::plain(message))` |
| `host.send_player` | `{"uuid", "message"}` | `Player::new(uuid).send(Text::plain(message))` |
| `host.plugin_message` | `{"uuid", "name", "channel", "hex"}` | `Player::new(uuid).plugin_message(channel, &hex_decode(hex))` — S2C custom payloads from `ServerPlayNetworking.send` |
| other | — | error response `unsupported host call` |

The JVM side exposes the same host calls to mods as `Soulshale.broadcast(String)` and
`Soulshale.sendToPlayer(String, String)`.

## 6. Threading and deadlock rules

- **Rust side.** The server tick thread executes a plugin callback (a mod command or a player
  event) and calls `FabricHost::call`, blocking on a channel with a timeout (15 s for command and
  event calls). The JVM never pushes game logic onto the tick thread. Requests coming *from* the
  JVM are handled on the host's stdout reader thread. Those handlers may only use plugin API
  calls that are thread-safe (messages and broadcasts are). A handler must never call
  `FabricHost::call` (it would wait on itself); the type system does not enforce this, the
  plugin's handler does not do it.
- **JVM side.** `BridgeServer` has one reader thread for stdin (it only completes pending
  responses and hands incoming requests to a single worker thread) and one worker thread for
  requests from Rust. While the worker runs a mod command or event handler, a mod may call back
  into Rust (`Soulshale.broadcast`) and wait for the answer: the reader thread is free and
  completes it. The test `bridge-upcall` exercises exactly this path.
- **No global locks on the hot path.** No game tick touches the bridge unless a mod registered a
  handler for that event or a mod command runs. With no `mods/` the plugin does not even start a
  JVM.

## 7. Lifecycle

1. Server starts → plugin host loads `plugins/fabric` → `FabricLayer::load`.
2. `soulshale-mods` resolves `mods/`. Errors (missing dependency, version mismatch, duplicate id,
   Bukkit jar in `mods/`, broken metadata, pin mismatch) fail the plugin load with all problems
   listed. Client-only mods are skipped. No server-side mods → idle, no JVM.
3. Runtime jars are verified against SHA-256; missing ones are downloaded from
   `maven.fabricmc.net` into `mods/.cache/fabric/runtime` (the only network access; can be
   pre-seeded offline).
4. The JVM starts, Fabric Loader resolves and loads mods, entry points run, `runtime.ready`.
   Readiness timeout: 180 s; on failure the plugin logs the tail of the JVM output and fails.
5. Commands from `commands.list` are registered as Soulshale commands (literal + greedy `args`);
   `PlayerJoin` and `PlayerLeave` handlers are registered.
6. Runtime: commands and events call into the JVM; host calls come back through the plugin API.
7. Shutdown (`/stop`, restart): `FabricLayer::disable` sends `shutdown`, closes stdin, waits up to
   5 s, kills the JVM if needed.

If the JVM dies unexpectedly, pending calls fail immediately with "the Fabric JVM closed the
bridge"; later commands/events return errors that the server logs. Automatic restart or circuit
breaking is **not implemented yet**.

## 8. Compatibility boundary (honest scope)

Fabric Loader, Mixin and nested jars are real. What mods can *do* is limited by the API surface
the JVM actually provides:

- Implemented today: mod metadata/dependencies, entry points, Mixin on classes loaded by Knot
  (the bridge's own classes such as `PlayerJoinEvent` — not yet on `net.minecraft.*` classes),
  commands with arguments and replies, join/leave events with message change/cancel, host
  broadcasts and player messages.
- **Not implemented yet**: the `net.minecraft.*` class hierarchy (named or intermediary), Fabric
  API modules, registries/blocks/items/entities, inventories, world access, custom packets and
  client-mod handshakes. Mods written against `net.minecraft` or `net.fabricmc.fabric.api.*`
  will fail to load or link. Only mods written against `dev.soulshale.fabric.api` run today.
- The runtime is pinned to Minecraft 1.21.1 (Fabric Loader 0.20.1, intermediary 1.21.1). The
  native Minecraft 1.21.1 port of the Rust engine is in progress; until it lands, the engine
  version and the Fabric runtime version differ (see [PORTING_1.21.1.md](PORTING_1.21.1.md)).
  The bridge API is the only surface mods see, so this does not change what the current bridge
  exposes.

See [MOD_COMPATIBILITY.md](MOD_COMPATIBILITY.md) for the feature-by-feature matrix and the
Fabric API / NeoForge analysis.

## 9. Security model

- Java mods are **arbitrary code**. The sidecar JVM runs as the same operating-system user as the
  server; it is **not a sandbox**. A mod can read/write any file that user can, open sockets and
  use CPU and its heap. Do not install untrusted mods.
- The process boundary protects the Rust core from JVM crashes and bounds the mod heap
  (`-Xmx`). It does not protect the filesystem or the network from malicious mods.
- Integrity: runtime artifacts are pinned by SHA-256; `SOULSHALE_FABRIC_PINS` restricts `mods/`
  jars to listed SHA-256 hashes (same idea as `plugins.pins` and `plugins.openbukkit.pins`).
- Bridge robustness: malformed lines are logged and ignored; unknown methods get error
  responses; calls time out; a closed bridge fails pending calls. Limits that are still missing:
  an upper bound on line length from the JVM and per-mod permissions. The JVM is treated as
  trusted-but-fallible, the way native plugins are.
- `SOULSHALE_FABRIC_CLIENT_REQUIRED` lists mods that must be installed on the server (and thus
  on matching clients); startup fails if one is missing. A network handshake that tells clients
  which mods to have is not implemented.

## 10. Measured behaviour

Measured in this fork on Windows 11 (12 logical cores, 32 GB RAM, NTFS) with the `release-fast`
server profile (optimised, debug symbols, no LTO), JDK 21 (Temurin 21.0.10), Fabric Loader
0.20.1, `-Xmx256m`, the two test mods, an existing world, 5-second idle window. Script:
`E:\projects\mineJAR\perf\measure.mjs` (outside the repository, a local measurement driver).

| Scenario | Start to `Done` (existing world) | Server working set | Java working set | Total working set | Total private | Idle CPU |
|---|---:|---:|---:|---:|---:|---:|
| Upstream server, no Fabric plugin | 13.7 s | 75 MiB | — | 75 MiB | 58 MiB | ~0.0 % of a core |
| Fabric plugin installed, `mods/` empty | 18.0 s | 72 MiB | — (no JVM) | 72 MiB | 55 MiB | ~0.0 % |
| Fabric plugin + 2 test mods | 12.8 s | 79 MiB | 74 MiB | 153 MiB | 182 MiB | ~0.0 % |

Observations, not extrapolations:

- **No mods, no JVM.** With the plugin installed and no server-side mod in `mods/`, the log
  prints `Fabric: no server-side Fabric mods in .\mods; the JVM is not started`, no `java`
  child process exists, and memory stays at the server-only level (the 75 vs 72 MiB and
  13.7 vs 18.0 s differences are run-to-run noise: startup time is dominated by world and data
  loading and varied by several seconds between runs).
- **With mods**, the Fabric JVM adds about **74 MiB working set (120 MiB private)** at
  `-Xmx256m` for two tiny mods, and the server process itself stays around 79 MiB. The JVM
  reached `runtime.ready` about 1.2 s after process start (Fabric Loader log timestamps), well
  before the server prints `Done`.
- **Idle CPU** of server + JVM was below measurement resolution (under 0.05 CPU-seconds in a
  5 s window). Tick cost with mods loaded was not benchmarked separately; a tick only calls the
  bridge when a mod registered a handler for that event or a mod command runs.
- **Bridge latency** (`soulshale-fabric` test, debug build of the Rust test binary, Windows
  pipes): empty `ping` round trip **163 µs** average over 200 calls; full mod command round trip
  (`commands.execute` → mod handler → host broadcast? no, reply only) **199 µs** average over
  100 calls. This is the blocking time a tick thread spends when a mod command or a join/leave
  event calls into the JVM; no listener registered → no call.
- These are prototype numbers from one machine and two tiny mods; large mod packs will grow
  the JVM heap and startup time, and the 26.4.1 upstream engine is what was measured (the
  native 1.21.1 port is not finished). They show the order of magnitude, not a guarantee.

## 11. Work not done yet

- `net.minecraft` (intermediary) class layer and Fabric API modules; this is the largest gap to
  real published mods.
- In-process JVM option (would have to share the Open Bukkit Layer's JVM or replace it).
- Automatic restart and health checks of the sidecar JVM; line-size limit; per-call timeouts per
  mod.
- More events (chat, block place/break, interact, inventory, entity), world/item/inventory access,
  custom registries, plugin channels/custom payloads, client-mod handshake.
- Packaging: release archives including the Fabric layer plugin and jars, and auto-install into
  `plugins/fabric/` when `mods/` has jars (today the plugin package is installed manually, see
  MOD_SUPPORT.md).
- NeoForge: only researched; see MOD_COMPATIBILITY.md.
