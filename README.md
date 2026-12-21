<p align="center">
  <b>Soulshale 1.21.1 fork — Minecraft Java Edition server in Rust with Fabric mod support</b><br>
  A fork of <a href="https://github.com/hthoene/soulshale">hthoene/soulshale</a> that targets Minecraft 1.21.1
  and adds a Java mod layer (Fabric Loader) on top of the Rust core.
</p>

> **Project status (honest):** this fork is work in progress.
> - **Java mods (Fabric Loader 0.20.1 for 1.21.1)** — working prototype: real Fabric Loader, dependency
>   resolution, nested jars, entry points, Mixin, commands, player join/leave events and host calls run
>   through a bridge API. Published mods built against `net.minecraft` / Fabric API do **not** run yet.
> - **Native Minecraft 1.21.1 game engine** — **not complete.** The Rust engine inherited from upstream
>   still runs Minecraft 26.4.1 on `main`/`develop`. The 1.21.1 data extractor, item components, switch
>   pipeline and change report are done; the Rust code port is in progress on `port/minecraft-1.21.1`.
> - **NeoForge / Forge** — detected and refused; architecture researched and documented, not implemented.

## What this fork is

[Upstream Soulshale](https://github.com/hthoene/soulshale) is a Minecraft: Java Edition server written in
Rust that aims to play exactly like Vanilla, fast and low on RAM. This fork keeps that Rust core and its
architecture (native/WASM plugins, the Open Bukkit Layer for Paper/Spigot plugins, generation from Mojang's
official data, Vanilla parity test harness) and adds, in stages:

1. **Minecraft 1.21.1** (protocol 767, data version 3955) as the native game version.
2. **Fabric 1.21.1 mod support** for jars in `mods/`, with real Fabric Loader and Mixin, without turning
   Soulshale into a Java server: the Rust server keeps the tick loop, worlds, entities, networking and
   saving; Fabric runs in a separate JVM process and talks to the core over a versioned bridge.
3. **A path for other loaders** (NeoForge, Forge): separate detection, common loader boundaries and
   documented constraints, without mixing them with Bukkit/Paper plugins.

## Status

| Capability | Status |
|---|---|
| Minecraft 1.21.1 (native engine) | In progress — data pipeline done, change report 2,607 lines, 29 affected code areas; engine still 26.4.1 |
| Vanilla parity (1.21.1) | Not verified — needs the engine port and regenerated goldens |
| Java Bridge (sidecar JVM, JSON protocol) | Working prototype — tested end to end |
| Fabric Loader 0.20.1 (1.21.1) | Working prototype — real Loader, entry points, nested jars, Mixin, dependency resolution |
| Fabric API | Not working — needs the `net.minecraft` class layer (49 modules in 0.116.19+1.21.1) |
| Mods written against `net.minecraft` | Not supported yet |
| Mods written against the bridge API (`dev.soulshale.fabric.api`) | Supported: commands, join/leave events, broadcast/send, Mixin on bridge classes |
| Forge | Not implemented (detected and refused) |
| NeoForge | Not implemented (detected and refused, architecture researched) |
| Rust/WASM plugins | Preserved (untouched) |
| Paper/Spigot plugins (Open Bukkit Layer) | Preserved (untouched; kept in `plugins/`, never mixed with `mods/`) |

Details, evidence and limits:

- [docs/PORTING_1.21.1.md](docs/PORTING_1.21.1.md) — audit of upstream and git history, pipeline results,
  compile map, what was implemented for 1.21.1, the plan and the blockers.
- [docs/MOD_SUPPORT.md](docs/MOD_SUPPORT.md) — how to install and run Fabric mods, configuration, how to
  write a mod for the bridge API, tests and limits.
- [docs/ARCHITECTURE_JAVA_BRIDGE.md](docs/ARCHITECTURE_JAVA_BRIDGE.md) — alternatives evaluated, chosen
  architecture, protocol, threading, lifecycle, security model.
- [docs/MOD_COMPATIBILITY.md](docs/MOD_COMPATIBILITY.md) — support matrix, Fabric API analysis, Forge and
  NeoForge comparison and constraints, ecosystem separation.

## Features (current build)

- Upstream Soulshale's Rust server (Minecraft 26.4.1 engine, Vanilla world generation, mobs, redstone,
  commands, survival, multi-version clients, Bedrock, world formats, plugins) — unchanged.
- **Fabric mod layer** (`plugins/fabric/` + `mods/`):
  - reads and validates `fabric.mod.json`, resolves dependencies against `minecraft 1.21.1`,
    `fabricloader 0.20.1`, `java 21`, reports conflicts and cycles, follows nested jars (Jar-in-Jar),
    enforces SHA-256 pins;
  - starts a real **Fabric Loader 0.20.1** JVM (pinned, SHA-256 verified downloads) only when server-side
    mods exist; without mods no Java starts;
  - invokes `preLaunch`, `main` and `server` entry points, applies **Mixin** transformations to bridge
    classes, loads nested mods;
  - registers mod commands into the Soulshale command tree, forwards player join/leave events (with
    message change/cancel), and serves mod calls back into the server (`broadcast`, `send_to_player`);
  - refuses Bukkit/Paper, NeoForge and Forge jars in `mods/` with clear messages (paper plugins belong
    in `plugins/`).

## Building from source

Prerequisites: Rust (pinned by `rust-toolchain.toml`), JDK 21+ for the Fabric bridge and as `JAVA_HOME`
(the 26.4.1 data generator downloads JDK 25 automatically when needed or finds it via `JAVA_HOME_25_X64`),
network on the first build, `curl`.

```sh
git clone https://github.com/tvin4/soulshale.git
cd soulshale
git checkout develop

cargo build -p soulshale -p soulshale-fabric-layer        # server + Fabric layer plugin
cargo test -p soulshale-mods -p soulshale-fabric -p soulshale-fabric-layer
# whole-server end-to-end test of the Fabric layer (after the build above):
cargo test -p soulshale-fabric-layer --test server_e2e -- --ignored --nocapture
```

The first build extracts Vanilla data from Mojang's server jar into a local cache (see
[docs/development.md](docs/development.md)). The Fabric runtime (Fabric Loader, Mixin, ASM, intermediary)
is downloaded on the first Fabric test or server start and verified by SHA-256.

### Running Fabric mods

```sh
# 1. install the plugin package (until release archives include it)
mkdir -p server/plugins/fabric
cp target/debug/soulshale server/                              # soulshale.exe on Windows
cp crates/soulshale-fabric-layer/plugin.toml server/plugins/fabric/
cp target/debug/libsoulshale_fabric_layer.so server/plugins/fabric/   # .dll / .dylib elsewhere
cp target/fabric-bridge/soulshale-fabric-launcher.jar target/fabric-bridge/soulshale-fabric-bridge.jar \
   server/plugins/fabric/
# 2. put Fabric mod jars into server/mods/ and start the server
#    (with SOULSHALE_JAVA pointing to a Java 21+ runtime, or java on PATH)
```

Full instructions, environment variables and the mod API are in [docs/MOD_SUPPORT.md](docs/MOD_SUPPORT.md).

### Running the 1.21.1 port preview

```sh
cargo xtask version update 1.21.1 --no-test    # writes target/version/1.21.1/change-report.md
```

This does not change the pinned version; see [docs/PORTING_1.21.1.md](docs/PORTING_1.21.1.md).

## Branches and workflow

| Branch | Purpose |
|---|---|
| `main` | Stable state of the fork (docs, releases); never receives unfinished code |
| `develop` | Integration branch of the fork |
| `port/minecraft-1.21.1` | Native Minecraft 1.21.1 port: extractor/pipeline fixes, tag handling, report |
| `feature/java-bridge` | Java bridge crates, Java host, protocol, mod API, tests, docs |
| `feature/fabric-loader` | Fabric Loader integration (included in `feature/java-bridge` until split/landing) |

Remotes: `origin` = `https://github.com/tvin4/soulshale` (this fork), `upstream` =
`https://github.com/hthoene/soulshale`. Changes land through pull requests into `develop`; `upstream/dev`
can be fetched and merged at any time.

CI for the fork: [`.github/workflows/fork-ci.yml`](.github/workflows/fork-ci.yml) runs formatting, the
repository's own lint suite (`cargo xtask lints`: clippy with clean-code rules, platform layer, crate
layers, crate table, unsafe count), the provenance scan, Java bridge tests (real Fabric Loader) and the
whole-server Fabric end-to-end test on Linux with JDK 21. Upstream's own large `ci.yml` is kept for manual
dispatch only (it is written for upstream's release process and runners).

## Upstream Soulshale

- Repository: https://github.com/hthoene/soulshale — author: Hannes Thöne and contributors.
- Website: https://soulshale.org · Docs: https://docs.soulshale.org · Discord: https://discord.soulshale.org
- Upstream README highlights: Vanilla parity, Rust core, low memory, native/WASM plugins, Open Bukkit Layer
  for Paper/Spigot plugins, world compatibility, profiles (`balanced` / `vanilla`), runs on Windows, Linux,
  macOS, Docker and Pterodactyl.
- This fork is not affiliated with Mojang, Microsoft, the Fabric project, NeoForge or the Bukkit project.
  "Minecraft" is a trademark of Mojang AB.

## Contributing

Read [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md) of the upstream project: code, comments
and documentation are in English, no crash points on input paths, operating-system access only through
`soulshale-platform`, no Mojang code or extracted data in the repository, and provenance rules for
third-party material. For this fork, keep `docs/` in sync with behaviour and state limits honestly.

## License

[Apache License 2.0](LICENSE), as upstream. Original copyright: Hannes Thöne. Fork changes are contributed
under the same license (inbound = outbound). Third-party material notices are in [NOTICE](NOTICE).
