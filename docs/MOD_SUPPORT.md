# Java mods (Fabric) in Soulshale

Soulshale can load Java mods from `mods/` through a real, unmodified **Fabric Loader 0.20.1** for
**Minecraft 1.21.1** running in its own JVM process next to the Rust server. The Rust core keeps
the tick loop, worlds, entities, networking and saving. This page is the practical guide: what
works, how to install and run mods, how to write a mod for the bridge API, and what the limits are.

> **Status: prototype.** The loader integration is real and tested end to end (Fabric Loader
> resolves mods, runs entry points, applies Mixin transformations, nested jars work, commands and
> player events reach the server). Only mods written against the bridge API
> (`dev.soulshale.fabric.api`) run today; mods compiled against `net.minecraft.*` or Fabric API
> do not yet link. Read [MOD_COMPATIBILITY.md](MOD_COMPATIBILITY.md) before expecting a
> particular published mod to work.

## How it fits into Soulshale

Soulshale has four separate extension mechanisms. They do not interfere with each other:

| Extension | Folder | Runs on | Loaded by |
|---|---|---|---|
| Native plugins (Rust/C) | `plugins/<id>/` | server process | plugin host |
| WebAssembly plugins | via the WASM plugin layer | sandboxed WASM | the WASM layer plugin |
| Paper/Spigot plugins | `plugins/*.jar` (`plugin.yml`) | a JVM inside the server process | Open Bukkit Layer |
| **Fabric mods** | **`mods/*.jar`** (`fabric.mod.json`) | **a separate JVM process** | **Fabric Loader + `plugins/fabric/`** |

A jar is classified by its descriptor: `fabric.mod.json` → Fabric, `META-INF/neoforge.mods.toml`
→ NeoForge (recognised, its mods and version requirements are listed, not supported yet),
`META-INF/mods.toml` → Forge (same, not supported), `plugin.yml`/`paper-plugin.yml` →
Paper/Spigot. A Bukkit/Paper jar placed into `mods/` is refused with a message telling you to
put it into `plugins/`; it is never loaded as a Fabric mod.

## Installing the Fabric layer plugin

The layer is the native plugin package `plugins/fabric/` (id `fabric`). It contains:

| File | What |
|---|---|
| `plugin.toml` | plugin manifest (`crates/soulshale-fabric-layer/plugin.toml`) |
| `soulshale_fabric_layer.dll` / `libsoulshale_fabric_layer.so` / `libsoulshale_fabric_layer.dylib` | the plugin library |
| `soulshale-fabric-launcher.jar` | JVM application class path: `LoaderMain`, `SoulshaleGameProvider` |
| `soulshale-fabric-bridge.jar` | loaded by Fabric's Knot class loader: host, protocol, mod API |

Until release archives include the plugin, build them from source. The helper script builds the
server and plugin, builds the bridge jars, and installs the package into `<server>/plugins/fabric/`:

```sh
# from a checkout with JDK 21+ (JAVA_HOME) and Rust:
scripts/install-fabric-layer.sh server            # debug build, installs into ./server/plugins/fabric
scripts/install-fabric-layer.sh server --release-fast
```

Or do the steps by hand:

```sh
# in the repository, with JDK 21+ (JAVA_HOME) and Rust
cargo build --release -p soulshale -p soulshale-fabric-layer
cargo test -p soulshale-fabric --no-run   # or run the test below once to build the jars
cargo test -p soulshale-fabric            # downloads the pinned Fabric runtime, builds the jars

mkdir -p server/plugins/fabric
cp target/release/soulshale* server/                    # the server binary
# Linux: target/release/libsoulshale_fabric_layer.so; macOS: libsoulshale_fabric_layer.dylib
cp target/release/libsoulshale_fabric_layer.so server/plugins/fabric/
cp crates/soulshale-fabric-layer/plugin.toml server/plugins/fabric/
cp target/fabric-bridge/soulshale-fabric-launcher.jar target/fabric-bridge/soulshale-fabric-bridge.jar server/plugins/fabric/
```

Then put Fabric mod jars into `server/mods/` and start the server. The Fabric runtime jars
(Fabric Loader 0.20.1, SpongePowered Mixin 0.17.5, intermediary mappings 1.21.1, ASM 9.10.1)
are downloaded on the first start into `server/mods/.cache/fabric/runtime/` and verified against
the SHA-256 hashes pinned in `java/fabric-bridge/runtime/fabric-runtime.toml`; to run offline,
copy the jars from `target/fabric-bridge/runtime/` (or another server) there beforehand.

Without any jar in `mods/` (or with only client-only mods) the plugin stays idle: **no JVM is
started**, no Java is needed.

## Running mods

- `mods/` holds top-level `*.jar` files. Nested jars declared in `fabric.mod.json` (`jars`) are
  loaded by Fabric Loader and are also inspected by the Rust resolver (dependency checks, pins,
  duplicates).
- Mods with `"environment": "client"` are skipped on the server, as Fabric Loader does.
- Dependencies on `minecraft` (1.21.1), `fabricloader` (0.20.1) and `java` (21) are resolved
  against those built-in versions; `depends`, `breaks`, `conflicts` and `provides` are honoured.
  Missing or mismatched dependencies fail the plugin load with every problem listed; a circular
  dependency is reported as a cycle.
- Fabric Loader resolves the same mods again inside the JVM (it is the authority for class
  loading); the Rust pre-flight gives server-side error messages and enforces the pins.

### Configuration (environment variables)

The layer has no `soulshale.toml` section yet; it is configured through environment variables
(read when the plugin loads):

| Variable | Default | Meaning |
|---|---|---|
| `SOULSHALE_JAVA` | `java` from `PATH` | The `java` program of the JVM (Java 21 or newer). |
| `SOULSHALE_FABRIC_HEAP_MB` | `1024` | Maximum JVM heap (`-Xmx`; the JVM starts with `-Xms16m`). |
| `SOULSHALE_FABRIC_PINS` | empty | Comma-separated allowed SHA-256 hashes of jars in `mods/` (`hex` or `name=hex`). Non-empty: every top-level jar must be listed, otherwise nothing loads. |
| `SOULSHALE_FABRIC_CLIENT_REQUIRED` | empty | Comma-separated mod ids that must be installed on the server (and therefore on joining clients). Startup fails if one is missing. |
| `SOULSHALE_FABRIC_JVM_ARGS` | empty | Extra JVM arguments (whitespace separated), e.g. `-Dfabric.log.level=debug`. |
| `SOULSHALE_FABRIC_MODS_DIR` | `<server>/mods` | Mods folder (tests or custom layouts). |
| `SOULSHALE_FABRIC_RUNTIME_DIR` | `<mods>/.cache/fabric/runtime` | Where the pinned runtime jars live. |
| `SOULSHALE_FABRIC_LAUNCHER_JAR`, `SOULSHALE_FABRIC_BRIDGE_JAR` | next to `plugin.toml` | Override the two bridge jars. |

The JVM runs with the server folder as working directory; Fabric Loader writes its cache to
`.fabric/` and creates `config/` there, as any Fabric server does.

### What the server logs

With two test mods loaded the server log shows the real Fabric Loader output forwarded from the
JVM, then one line from the layer:

```
[Plugin thread/INFO]: [fabric] [..] [INFO] [FabricLoader/GameProvider]: Loading Minecraft 1.21.1 with Fabric Loader 0.20.1
[Plugin thread/INFO]: [fabric] [..] [INFO] [FabricLoader/]: Loading 6 mods:
[Plugin thread/INFO]: [fabric] [..] [INFO] [FabricLoader/]: 	- soulshale-bridge-test 1.0.0
[Plugin thread/INFO]: [fabric] [..] [INFO] [FabricLoader/]: 	   \-- soulshale-nested-test 1.0.0
[Plugin thread/INFO]: [fabric] [..] [INFO] [FabricLoader/Mixin]: SpongePowered MIXIN Subsystem Version=0.8.7 ... Service=Knot/Fabric Env=SERVER
[Server thread/INFO]: [fabric] Fabric: loaded 2 mod(s) and 5 command(s): soulshale-nested-test 1.0.0, soulshale-bridge-test 1.0.0
```

If the mods cannot be resolved, each problem is logged (`Fabric: mods/x.jar: ...`) and the plugin
fails with the list; the server keeps running without it. If the JVM dies, its last output is
logged.

## Writing a mod for the bridge API

A mod is a normal Fabric mod jar: a `fabric.mod.json` (schema 1) and classes compiled against the
bridge jar + Fabric Loader jar (JDK 21). Entry points are Fabric's own interfaces:

```json
{
  "schemaVersion": 1,
  "id": "my-mod",
  "version": "1.0.0",
  "environment": "*",
  "entrypoints": { "main": ["com.example.MyMod"], "server": ["com.example.MyServerMod"] },
  "mixins": ["mymod.mixins.json"],
  "depends": { "fabricloader": ">=0.16.0", "minecraft": "~1.21.1", "java": ">=21" }
}
```

```java
package com.example;

import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import net.fabricmc.api.ModInitializer;

public final class MyMod implements ModInitializer {
  @Override
  public void onInitialize() {
    Soulshale.registerCommand("greet", "Says hello", ctx ->
        CommandResult.reply("Hello, " + ctx.getSenderName() + "! args=" + ctx.getArgLine()));

    Soulshale.onPlayerJoin(event ->
        event.setJoinMessage(event.getPlayerName() + " joined the server"));

    Soulshale.onPlayerLeave(event -> event.setCancelled(false));
  }
}
```

API surface (`dev.soulshale.fabric.api`):

| API | Meaning |
|---|---|
| `Soulshale.registerCommand(name, description, handler)` | Registers `/name` (or `/name <args>`, passed as `CommandContext.getArgs()` / `getArgLine()`). Handler returns `CommandResult.reply(...)`, `.replyAndBroadcast(reply, broadcast)`, `.broadcast(...)` or `.fail(...)`. Duplicate command names fail initialization (the later mod fails). Names: lowercase letters, digits, `_`, `-`, `.`. |
| `Soulshale.onPlayerJoin(Consumer<PlayerJoinEvent>)`, `onPlayerLeave(...)` | Handlers run in registration order when a player joins/leaves. `PlayerJoinEvent`: `getPlayerName()`, `getPlayerUuid()`, `getJoinMessage()`, `setJoinMessage(String)`, `isCancelled()`, `setCancelled(boolean)`. |
| `Soulshale.broadcast(String)` | Chat message to every player via a host call (works from inside command/event handlers). |
| `Soulshale.sendToPlayer(uuidString, String)` | Chat message to one player via a host call. |
| `dev.soulshale.fabric.api.event.PlayerJoinEvent` | A bridge class loaded by Knot: Mixins can target it (the test mod's Mixin appends ` [mixin]` to every join/leave message through `@Inject` on `getJoinMessage`). |

Commands are registered during the `main`/`server` entry points. A command name that collides
with an existing Soulshale command is logged and skipped for that mod; the rest keep working.

## Testing

| Command | What it checks | Needs |
|---|---|---|
| `cargo test -p soulshale-mods` | metadata, versions/predicates, jar classification, nested jars, dependency resolution, cycles, pins, ecosystem refusals (21 tests) | nothing |
| `cargo test -p soulshale-fabric` | pinned runtime download + SHA-256, Java build, real Fabric Loader 0.20.1 boot, entry points, Mixin, nested jar, commands, events, host upcalls, shutdown (unit + `fabric_host` integration test) | JDK 21+, network on first run |
| `cargo test -p soulshale-fabric-layer` | settings, UUID handling, host call validation, client-required check | nothing |
| `cargo build -p soulshale -p soulshale-fabric-layer` then `cargo test -p soulshale-fabric-layer --test server_e2e -- --ignored` | the real server with the plugin and mods, console commands, clean stop | built server and plugin |

The real test mods are in `java/fabric-bridge/testmods/bridge-test` (main + server entry points,
Mixin on `PlayerJoinEvent`, nested jar) and `java/fabric-bridge/testmods/nested-test`. They are
built from source by `soulshale_fabric::build::build_test_mods`; no class files or jars are
committed (provenance rules).

## Limits (what does not work yet)

- Mods compiled against `net.minecraft.*` / `net.fabricmc.fabric.api.*` (i.e. almost every
  published mod) do not link: the bridge does not provide Minecraft's class hierarchy or Fabric
  API yet.
- Mixins work on classes in the bridge game class path; there are no `net.minecraft` classes to
  mix into yet.
- No registry/block/item/entity/inventory/world access, no custom packets, no client handshake,
  no resource/data packs from mods.
- No automatic restart of a crashed JVM, no `soulshale.toml` section, no automatic plugin
  installation; a Java crash ends the mod layer until the server restarts.
- Java mods are not sandboxed (see [ARCHITECTURE_JAVA_BRIDGE.md](ARCHITECTURE_JAVA_BRIDGE.md#9-security-model)).

The planned order for closing these gaps is in [MOD_COMPATIBILITY.md](MOD_COMPATIBILITY.md).

## Performance and resource use (measured)

Release-fast build on Windows 11 (12 logical cores, 32 GB RAM), JDK 21, `-Xmx256m`, existing
world, idle for 5 s after `Done`:

| Scenario | Start to `Done` | Server WS | Java WS | Total WS | Total private | Idle CPU |
|---|---:|---:|---:|---:|---:|---:|
| Upstream server, no Fabric plugin | 13.7 s | 75 MiB | — | 75 MiB | 58 MiB | ~0 % |
| Fabric plugin, `mods/` empty | 18.0 s | 72 MiB | — (no JVM) | 72 MiB | 55 MiB | ~0 % |
| Fabric plugin + 2 test mods | 12.8 s | 79 MiB | 74 MiB | 153 MiB | 182 MiB | ~0 % |

- Without server-side mods the JVM is not started (`Fabric: no server-side Fabric mods in
  .\mods; the JVM is not started`) and memory stays at server-only levels; the 3–4 s start
  difference between the first two rows is run-to-run noise (startup is dominated by world and
  data loading).
- With two tiny mods the JVM adds ~74 MiB working set (120 MiB private) at `-Xmx256m`; raising
  `SOULSHALE_FABRIC_HEAP_MB` raises the cap, real usage depends on the mods.
- Bridge round trip (debug test binary, Windows pipes): `ping` 163 µs average, a full mod
  command 199 µs average. The tick thread only waits on the bridge when a mod command runs or a
  registered player event fires.
- Not yet measured: tick time with many mods, large mod packs, Linux numbers, native 1.21.1
  engine (not finished). Treat the table as order-of-magnitude evidence from one machine.
