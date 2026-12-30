# Mod compatibility

What works with Java mods in this fork, what does not, and what integrating Fabric API,
Forge and NeoForge would take. The support matrix reflects what the automated tests actually
exercise; nothing in it is aspirational.

## 1. Support matrix

Legend: **works** = implemented and covered by an automated test; **partial** = implemented with
the stated limit; **not implemented** = absent or refused with a clear message.

### Fabric mods (Minecraft 1.21.1, Fabric Loader 0.20.1)

| Capability | Status | Evidence / limit |
|---|---|---|
| Discovery of `mods/*.jar` | works | `soulshale-mods` tests; server E2E |
| `fabric.mod.json` schema 1 parsing and validation (id, version, environment, entry points, mixins, jars, dependencies, provides) | works | unit tests in `soulshale-mods` |
| Version numbers and Fabric version predicates (`>=`, `<`, `~`, `^`, `x`, `*`, AND, `||`) | works | unit tests in `soulshale-mods/src/version.rs` |
| Dependency resolution against `minecraft` 1.21.1, `fabricloader` 0.20.1, `java` 21 | works | resolver tests, E2E mod |
| Missing dependency, version mismatch, duplicate id, circular dependency errors | works | resolver tests |
| `breaks` / `conflicts` / `provides` / `recommends` | works | resolver tests |
| Nested jars (Jar-in-Jar), recursive up to 4 levels | works | resolver tests; real Fabric Loader loads the nested test mod |
| Client-only mods (`environment: "client"`) skipped on the server | works | resolver tests |
| Jars of other ecosystems in `mods/` refused with a message (NeoForge, Forge, Bukkit/Paper, unknown) | works | resolver tests |
| SHA-256 pins for `mods/` jars | works | resolver tests |
| Fabric Loader 0.20.1 boot with an unmodified Loader and Mixin stack | works | `soulshale-fabric` integration test; server E2E log |
| `preLaunch`, `main`, `server` entry points | works | test mod has all three; assertions on logs/commands |
| SpongePowered Mixin 0.8.7 transformations | works on bridge and server stub classes | test mod's `@Inject` on `PlayerJoinEvent#getJoinMessage` changes the join/leave message; `fabric-lifecycle-events-v1` mixins inject into the bridge's `net.minecraft` server stubs and fire all server lifecycle/tick/world events |
| MixinExtras | works on bridge and server stub classes | `MinecraftServerMixin`'s `@WrapOperation` on `createWorlds` fires `ServerWorldEvents.LOAD` in the integration test |
| Access wideners | partial (wired, untested) | the game provider requests `CLASS_TWEAKS`; no test mod uses an access widener |
| Mod commands (literal + greedy arguments, reply, broadcast, failure) | works | E2E: `bridge-greet`, `bridge-broadcast`, `bridge-server`, `nested-ping` |
| Published Fabric API modules | partial: `fabric-api-base`, `fabric-command-api-v1`, `fabric-command-api-v2`, `fabric-lifecycle-events-v1`, `fabric-networking-api-v1` | see section 3; loaded unmodified from Fabric API 0.116.19 next to a test mod built against them (`fabric_host` integration test); other modules (object-builder, item groups, registries, ...) are not loaded yet |
| Fabric API commands (`CommandRegistrationCallback` v2 and legacy v1) | works | real `fabric-command-api-v2` Mixin injects into `net.minecraft.class_2170`; v2 and v1 callbacks register Brigadier commands (`fabric-api-command` → 7, `fabric-api-legacy-command` → 11) |
| Fabric API lifecycle / tick / world events | works (events dispatched by the host) | `ServerLifecycleEvents` (starting/started/stopping/stopped), `ServerTickEvents` (server and world tick start/end), `ServerWorldEvents` (load/unload) observed by the real test mod both through Mixin-injected own methods and through bridge calls; Fabric layer plugin forwards server start/stop, world load/unload and every tick. Block entity, entity and chunk events of the module exist in the API but are not driven by the Rust world yet |
| Player join / leave events with message change and cancellation | works | integration test (bridge) and server E2E; cancel flag covered by unit test of the response handling only (no client join in E2E) |
| Host calls from mods (`Soulshale.broadcast`, `sendToPlayer`) | works | `bridge-upcall` E2E: mod broadcasts from inside a command handler |
| Runtime pinned with SHA-256, verified download, offline reuse | works | `soulshale-fabric` test |
| No JVM without server-side mods | works | layer returns before starting a host; plugin E2E without mods not separately timed (code path) |
| `net.minecraft.*` classes (named or intermediary) | partial (intermediary subset) | `class_2960` ResourceLocation, `class_7157` CommandBuildContext, `class_2168` CommandSourceStack, `class_2170` Commands/CommandSelection, `class_2338` BlockPos, `class_2586` BlockEntity, `class_1297` Entity, `class_1937` Level, `class_2818` LevelChunk, `class_3218` ServerLevel, `class_3222` ServerPlayer, `class_3194` FullChunkStatus and `net.minecraft.server.MinecraftServer` with the method shapes the loaded Fabric API mixins inject into; no blocks/items/registries/real world state |
| Mixins targeting Minecraft classes | partial | only the classes listed above exist and are stubs shaped for `fabric-lifecycle-events-v1`; mixins with other targets (chunk generation/holder, data pack contents, living entity, player manager, chunk map) log a missing-target warning and are skipped |
| Blocks, items, entities, block entities, inventories, world access, registries | **not implemented** | no bridge API or Rust-side registration path |
| Custom packets, plugin channels, resource/data packs from mods | partial: custom payload registration, C2S dispatch and S2C send | `fabric-networking-api-v1` loads; mods register payload codecs (`PayloadTypeRegistry.playC2S()` / `playS2C()`) and global receivers (`ServerPlayNetworking.registerGlobalReceiver`). C2S: the Fabric layer registers non-`minecraft:` channels with the server plugin-channel router, announces them on join and forwards incoming player payloads through the bridge (`networking.receive`), which decodes them with the registered codec and calls the receiver. S2C: `ServerPlayNetworking.send(player, payload)` encodes the payload with its PLAY S2C codec in the bridge's stub network handler and calls `host.plugin_message`; the Rust layer sends it with `Player::plugin_message`. Verified with a real 1.21.1 client connected to a server running the six Fabric API modules and the test mod: `/fabric-api-networking-send <uuid> TestClient` logged `Fabric: sent payload on soulshale:probe to <uuid> (9 bytes)` while `TestClient` stayed connected until the server stop (no protocol error or disconnect files). Configuration/login phases, the client channel handshake and resource/data packs are not implemented yet |
| Client mod handshake (required mods / protocol check) | partial | `SOULSHALE_FABRIC_CLIENT_REQUIRED` fails startup if a required mod is not installed server-side; no network handshake yet |
| Fabric API's client entry points | not applicable on a server | client-only mods and client entry points are not run |
| Automatic restart of a crashed JVM | **not implemented** | pending calls fail with an error; plugin stays failed until server restart |
| Line-size limit on JVM output | **not implemented** | documented robustness gap |

**Bottom line:** real Fabric Loader, real Mixin engine, real metadata/dependency rules, real
nested jars, and five unmodified published Fabric API modules (`fabric-api-base`,
`fabric-command-api-v1`, `fabric-command-api-v2`, `fabric-lifecycle-events-v1`,
`fabric-networking-api-v1`) load and dispatch command, lifecycle/tick/world events and custom
payload codecs/receivers. Mods written against `dev.soulshale.fabric.api` work as before. A
published mod that only needs those Fabric API pieces can load; a mod that needs other Fabric
API modules, registries, blocks, items, entities or real world access still fails at class
loading and will not run yet.

## 2. What was tested

Test mods in `java/fabric-bridge/testmods` (built from source, never committed as jars):

- `soulshale-bridge-test`: `preLaunch` (prints loader version), `main` (registers
  `/bridge-greet`, `/bridge-broadcast`, `/bridge-upcall`, join handler), `server` (registers
  `/bridge-server`, leave handler), a Mixin on `PlayerJoinEvent`, and a nested jar.
- `soulshale-nested-test`: nested at `META-INF/jars/soulshale-nested-test-1.0.0.jar`, registers
  `/nested-ping`; the outer mod declares a dependency on it.
- `soulshale-fabric-api-test`: built against the published Fabric API 0.116.19 module jars
  (`fabric-api-base`, `fabric-command-api-v1`, `fabric-command-api-v2`,
  `fabric-lifecycle-events-v1`, `fabric-networking-api-v1`): creates an array-backed event with
  custom phases, registers commands through the v2 and legacy v1 callbacks, listens to server
  lifecycle, server/world tick and world load/unload events, registers a custom payload codec
  and a global receiver (`soulshale:probe`) and round-trips the payload through the stub
  `FriendlyByteBuf`; its commands report the event pipeline, lifecycle observations and the last
  payload received through the bridge.

Automated checks (all passing in this fork's runs):

- 21 tests in `soulshale-mods` (metadata, versions, predicates, jar classification, nested jars,
  resolution, conflicts, cycles, pins, ecosystem refusals).
- 4 unit tests and the `fabric_host` integration test in `soulshale-fabric`: real Fabric Loader
  0.20.1 boot, nested mod, commands, events, Mixin-modified message, host upcall, preLaunch log,
  clean shutdown, five real Fabric API modules, real v1/v2 command callbacks, lifecycle/tick/world
  events fired through Mixin-injected stub server methods and through bridge invokers, custom
  payload codec encode/decode round-trip, global receiver dispatch via the networking bridge
  (`networking.receive`) and S2C payload encoding through `ServerPlayNetworking.send` reaching
  the host as a `host.plugin_message` call. Real-client check (not automated in cargo): real
  1.21.1 client `TestClient` joined a server with the six Fabric API modules and the test mod;
  `/fabric-api-networking-send <uuid> TestClient` sent a 9-byte `soulshale:probe` payload to the
  connected player; the client stayed connected until the server stop.
- 6 unit tests in `soulshale-fabric-layer`.
- Minecraft 1.21.1 has no `cooking_fuel` item component: the fuel table is hardcoded in
  `AbstractFurnaceBlockEntity.getFuel`. `soulshale-gamedata` now falls back to those 1.21.1 burn
  times and furnace speeds when the 26.x data providers are zero.
- Minecraft 1.21.1 has no data-driven `brewing` recipes: its `BrewingRecipeRegistry` is
  hardcoded. When a 1.21.1 data pack defines no `brewing` recipes, `soulshale-gamedata` now
  generates the 51 fixed potion-to-potion mixes of 1.21.1 (including the 1.21 trial-chamber
  potions) plus the two container mixes (`potion + gunpowder -> splash_potion`,
  `splash_potion + dragon's breath -> lingering_potion`, preserving the bottle's
  `potion_contents`). `soulshale-game --lib`: **660 passed / 0 failed / 16 ignored**
  (676 tests; was 618 passed / 42 failed before the 1.21.1 gameplay fixes). Tests of features
  that do not exist in Minecraft 1.21.1 are `#[ignore]`d or use 1.21.1 fixtures (Creaking
  Heart 1.21.4, Copper Chests, `sign_text_front`/`sign_text_back` item components, Test
  Blocks/Test Instances 1.21.2+, colored bundles `red_bundle`, the Nautilus mount, the
  villager food component, Pale Moss Carpet 1.21.4). 1.21.1 `PistonBaseBlock.isPushable` also
  rejects obsidian, crying obsidian, respawn anchor and reinforced deepslate by block check
  (not only `PushReaction`).
  1.21.1 anvil repair materials are hardcoded in `Tiers`/`ArmorMaterials` (the
  `*_tool_materials`/`repairs_*_armor` item tags are later): `soulshale-gamedata` now falls back
  to the 1.21.1 materials (planks, stone tag, iron/diamond/gold/netherite ingots, leather,
  turtle/armadillo scute) for anvil repairs; `attribute_id` also accepts `minecraft:<name>` for
  the 1.21.1 `minecraft:generic.<name>` attributes. The `RangedAttribute` min/max table is back in
  1.21.1 registry order (max health 1..1024, not clamped to 1.0), fixing effect/health-boost,
  mob attribute round-trip and water movement efficiency tests; milk buckets clear effects by
  the 1.21.1 item class rule. 1.21.1 has no `friction_modifier`/`air_drag_modifier`
  attributes: their built-in identity (1.0) now gives mobs Vanilla's 0.6 block friction and
  0.91 air drag, fixing bee pollination and all mob air movement. Bee-pollinated blocks use
  `#minecraft:flowers` (1.21.1 `VALID_POLLINATION_BLOCKS`), not the later
  `#minecraft:bee_attractive` tag.
- 1.21.1 hardcoded villager trades: 1.21.1 has no `minecraft:villager_trade` or
  `minecraft:trade_set` registries. `soulshale-gamedata` now falls back to a built-in table of
  the 361 `VillagerTrades` listings (13 professions x 5 levels + 64/6 wandering-trader
  listings) exposed as 68 synthetic trade sets, including the random-sequences
  `minecraft:trade_set/<profession>/level_<n>`. Enchanting, dyeing, suspicious stew, tipped
  arrows, exploration maps and villager-type boats run through the existing loot-modifier /
  predicate path; exact vanilla random price scaling for enchanted items and books is
  approximated. The full `menu::merchant_tests` suite (7 tests, including generating offers
  from every built-in set) passes.
- 1.21.1 synched entity data layouts: removed the later age-locked field, cow/pig/chicken
  variant and sound-variant fields, zombie freezing, villager data-finalized and similar
  post-1.21.1 fields; restored 1.21.1 indices for horses, cats, wolves, pandas, axolotls,
  frogs, hoglins, camels, villagers, wolves' int anger, bees' int anger, slimes, item frames,
  paintings, minecarts (integer display block + custom display), boats (`DATA_ID_TYPE`),
  arrows (flags/pierce/effect-colour) and experience orbs (no synched fields). Both
  `player::encode::layout_tests` now pass against the 1.21.1 `entity_data.json`.
- 1.21.1 advancement predicates: the entity `type` key, `type_specific` objects (variant
  holders, player, lightning) and `type_specific`/wolf/frog/cat variants is accepted; the
  vanilla advancement scripted-event test passes. 1.21.1 wolf variants load from their
  `biomes` field; built-in cat/frog spawn selection and data-pack overrides are covered by
  `mob::variants::tests`. Ominous banners use the 1.21.1 unit `hide_additional_tooltip`
  component.
  `recipes_load_every_type`, `brewing_stand_brews_awkward_potions_with_blaze_powder`,
  `brewing_stand_makes_splash_and_lingering_potions`, `fuel_and_cooking_times`,
  `furnace_smelts_in_200_ticks_and_burns_coal`, `flower_beds_stack_and_face_the_player`,
  `entity_view::tests::keys_become_flags_and_values`, `fish_buckets_are_not_eaten`,
  `blocking::tests::shield_defaults` and `block::dispenser::tests::registry_matches_bootstrap`
  pass. 1.21.1 shields block by item class (no `blocks_attacks` component): `blocking.rs`
  provides the 1.21.1 shield defaults (5 tick delay, 90 degree block, durability threshold 3,
  5 s disable, `#minecraft:bypasses_shield`).
- 1.21.1-specific class rules restored in `soulshale-game`: `PinkPetalsBlock` is handled as the
  1.21.1 flower bed kind (placement, survival, bonemeal); the entity view test uses the 1.21.1
  `POSE` serializer id 21; honey bottles use 40 ticks and shields 72000 ticks as in their 1.21.1
  item classes (`blocks_attacks` is a later component).
- `server_e2e` (`#[ignore]`, run explicitly): real `soulshale` server, plugin in
  `plugins/fabric/`, mod in `mods/`, five console commands through the bridge, clean stop.

Resolver-only error cases tested with generated jars: missing dependency, version mismatch,
duplicate ids, circular and diamond dependencies, `provides`/`recommends`, client-only skip,
Bukkit/NeoForge/Forge/plain/invalid/nested-missing jars, pins, reserved built-in ids.

## 3. Fabric API: what full support needs

Fabric API `0.116.19+1.21.1` (the current build for 1.21.1) is an umbrella jar with **49 nested
module jars**. Two modules inspected directly:

- `fabric-command-api-v2`: depends on `fabric-api-base`, mixes into
  `CommandManager`, `EntitySelectorReader` and provides accessors for Brigadier argument types;
- `fabric-lifecycle-events-v1`: mixes into `MinecraftServer`, `PlayerManager`, `ServerWorld`,
  `World`, `LivingEntity`, `ChunkHolder` and others, and has a `main` entry point.

Every module is compiled against **intermediary** names (`net.minecraft.class_XXXX`) and relies
on Mixin injection into real Minecraft classes. Supporting Fabric API therefore requires, in
this order:

1. **A Java-side Minecraft API layer** with the class and method names mods link against. Two
   options:
   - *Intermediary-named bridge classes* (production-like): expose the subset under
     `net.minecraft.class_*` with intermediary method names, generated or authored from the
     pinned intermediary mappings. Published mods and Fabric API then need no recompilation.
   - *Named bridge classes* (development-like): only mods compiled against the same named
     classes work; not enough for published mods.
2. **A growing `net.minecraft` subset**, driven by what modules actually touch: text components
   (`Component`), identifiers (`ResourceLocation`), command source stack and command dispatcher,
   server and player handles, world/level and block positions, registries and holders, item
   stacks, events.
3. **Module-by-module Fabric API enablement**, starting with `fabric-api-base`,
   `fabric-command-api-v2` (real `CommandRegistrationCallback`) and
   `fabric-lifecycle-events-v1` (`ServerLifecycleEvents`, `ServerPlayerEvents`), then
   `fabric-networking-api-v1`, `fabric-object-builder-api-v1`, `fabric-item-group-api-v1`, ...
   Each module needs its Mixin target classes and methods to exist with the expected shapes.
4. **Bridge depth**: every API call has to map to a Rust operation (commands, events, world and
   entity reads/writes, registries, packets). Today the bridge exposes commands, two player
   events and two host calls.
5. **Client compatibility**: registries and packets mods add must be synchronized; the server
   must know which mods clients need (`SOULSHALE_FABRIC_CLIENT_REQUIRED` is the first step; a
   login/config-phase channel query is not built).

This is the main remaining engineering effort; it is a compatibility-layer project of its own,
not a configuration change. The current architecture (real Loader + Mixin + sidecar JVM +
bridge) is the right foundation: nothing in the design prevents adding intermediary-named
classes and Fabric API modules incrementally.

## 4. Forge and NeoForge

### Architecture comparison

| | Fabric | NeoForge (1.21.1: 21.1.x, latest 21.1.268) | Forge |
|---|---|---|---|
| Licence of the loader | Apache-2.0 (Loader), MIT (Mixin), Apache-2.0 (Fabric API) | LGPL-2.1 (NeoForge, ModLauncher, SecureJarHandler, EventBus) | LGPL-2.1 |
| Launch stack | Knot (`KnotClassLoader`) + SpongePowered Mixin; pluggable `GameProvider` interface | `BootstrapLauncher` → ModLauncher (`cpw.mods.modlauncher.Launcher`) with `ITransformationService`s, SecureJarHandler module layer, EventBus, Mixin integration, access transformers, coremods | ModLauncher + Forge's own transformation services (older code base) |
| Mod descriptor | `fabric.mod.json` | `META-INF/neoforge.mods.toml` (`modLoader="javafml"`, `[[mods]]`, `[[dependencies]]`, `[[mixins]]`, `features`) | `META-INF/mods.toml` |
| Entry model | `ModInitializer.onInitialize`, `DedicatedServerModInitializer` | `@Mod` class with constructor injected with `IEventBus`/`ModContainer`; `DeferredRegister` for registries; `RegisterEvent` | `@Mod` class, `DeferredRegister` |
| Events | Fabric API callbacks (Mixin hooks) | `NeoForge.EVENT_BUS` / mod bus, `@SubscribeEvent`, `RegisterEvent`; heavily tied to Minecraft classes in event signatures | MinecraftForge event bus |
| Game coupling | `GameProvider` is designed to be replaced (the prototype proves it) | Loader assumes the real Minecraft class hierarchy, Forge's patches and its own classes compile against Minecraft/`com.mojang` types | Same |
| Our status | real Fabric Loader 0.20.1 + Mixin 0.8.7; `fabric-api-base`, `fabric-command-api-v1`, `fabric-command-api-v2`, `fabric-lifecycle-events-v1` loaded and tested | prototype server plugin (`plugins/neoforge/`, crate `soulshale-neoforge-layer` + `soulshale-neoforge` + `java/neoforge-bridge`): real FML 4.0.45 `ModDiscoverer` over SecureJarHandler; bounded real ModLauncher 11.0.5 + FML 4.0.45 launch with a minimal `minecraft` module and FML `@Mod`/`EventBus` dispatch; **official runtime mode** (`SOULSHALE_NEOFORGE_MODE=official`, `soulshale-neoforge::official`): pinned official NeoForge 21.1.268 installer installs the patched Minecraft 1.21.1 server into a cache, genuine ModLauncher/FML boots it with real mods, and **unmodified Create 6.0.10 loads and boots** (Flywheel/Ponder from nested jars, `Create 6.0.10 initializing!`, `Done (...)`); **configuration-phase transfer gateway** sends players from Soulshale's port to the official server, and **`SOULSHALE_FORWARD_TO`** pipes raw TCP connections on Soulshale's port straight to the official backend (real NeoForge client with Create joined directly through Soulshale's port); companion mod `soulshale_bridge` exports the backend's real registry snapshot (Create: 643 blocks, 699 items, 114 block entities, 14 menus) and block/block-entity world snapshots to Soulshale (`/neoforge registry`, `/neoforge find`, `/neoforge cmd`, `/neoforge world`); the plugin writes `dynamic-registry.json` and Soulshale's Rust server registers those 643 blocks/699 items in its own dynamic registry (`/neoforge native place/get/item`), placing `create:cogwheel` natively in the Rust world and persisting it across restarts, but dynamic blocks are plain solid cubes without Create behaviour/block entities yet | detection only |

### Can NeoForge run on Soulshale?

- **Not with the Fabric provider model.** Fabric Loader has an explicit game-provider extension
  point; NeoForge's ModLauncher stack has no equivalent single seam. NeoForge's transformation
  services locate the game layer, patch classes (access transformers, coremods, Mixin) and build
  the mod list expecting `net.minecraft.*` and `com.mojang.*` classes on the module path.
- **What would be needed:**
  1. the same Java-side Minecraft API layer as for Fabric, but against **Mojang (named)** or
     SRG/NeoForge's runtime names, covering a much larger surface (NeoForge's own classes used by
     mods — `net.neoforged.neoforge.*`, `net.neoforged.bus.*` — reference Minecraft types in
     method signatures, so they cannot be loaded without them);
  2. a launcher that boots ModLauncher/BootstrapLauncher in a sidecar JVM with a custom
     transformation service or launch target that treats the bridge classes as the game layer
     and invokes mod constructors/event buses instead of `net.minecraft.server.Main`;
  3. a Rust-side counterpart of `DeferredRegister`/`RegisterEvent` (blocks, items, entities,
     menus, ...) and of NeoForge's event bus categories;
  4. a second sidecar JVM or sharing the loader JVM with Fabric — sharing is not possible without
     a unified launch layer; a separate JVM per loader is the realistic isolation boundary.
- **Licence constraints.** NeoForge, ModLauncher, SecureJarHandler and EventBus are LGPL-2.1.
  Soulshale's provenance rules forbid copying LGPL code into this Apache-2.0 repository. Using
  the upstream jars unmodified as pinned, hash-verified downloads (as this fork already does for
  Fabric Loader, Mixin and ASM) is the only acceptable path; any patches to them would have to
  live outside this repository and follow LGPL obligations. They must also be recorded in NOTICE
  if shipped.
- **Forge** is in the same family as NeoForge with an older code base and is even further away
  (the 1.21.1 Forge line also uses `META-INF/mods.toml` and ModLauncher); it is out of scope.

### Loader abstraction in this fork

- `soulshale-mods` classifies every jar (`JarKind::{Fabric, NeoForge, Forge, Bukkit, Unknown}`)
  and refuses non-Fabric jars in `mods/` with an ecosystem-specific message. No NeoForge or Forge
  mod is ever treated as a Fabric mod. For NeoForge and Forge jars `soulshale-mods::neoforge`
  parses the TOML descriptor (`[[mods]]`, `[[dependencies.<mod>]]`): the refusal names the mod
  ids, versions and the required `neoforge`/`forge` and `minecraft` ranges (e.g.
  `NeoForge mod \`examplemod\` 1.2.3 is not supported yet ... (requires examplemod -> neoforge
  [21.1.0,), examplemod -> minecraft [1.21.1,1.21.2))`). That is inspection only: no NeoForge
  class loading, ModLauncher or event bus runs.
- **NeoForge layer (`plugins/neoforge/`, this fork).** Wired into the server as the separate
  plugin `plugins/neoforge/` (`soulshale-neoforge-layer`, with `soulshale-neoforge` and
  `java/neoforge-bridge`). When that plugin is installed, the Fabric layer plugin leaves
  NeoForge jars in `mods/` to it instead of refusing them; without the NeoForge plugin the
  Fabric layer still refuses them. It has two selectable backends (`SOULSHALE_NEOFORGE_MODE`):
  the default `host` sidecar prototype described first below, and `official` which installs and
  launches the genuine official NeoForge 21.1.268 server (patched Minecraft 1.21.1 + real
  ModLauncher/FML) for unmodified published mods such as Create 6.0.10. The prototype host:
  - pins and SHA-256-verifies the real NeoForge 21.1.268 stack pieces it needs
    (`fancymodloader:loader:4.0.45` for `@Mod`/`@EventBusSubscriber`/`IModBusEvent` and FML mod
    discovery, `net.neoforged:bus:8.0.5` for the real `IEventBus`/`EventBus`,
    `mergetool:2.0.0:api` for `Dist`, `typetools:0.6.3`, `log4j-api:2.22.1`, ASM 9.10.1) and
    FML's discovery class path (`cpw.mods:modlauncher:11.0.5`, `cpw.mods:securejarhandler:3.0.8`,
    `net.neoforged:coremods:7.0.3`, JarJar 0.4.1 file systems/selector/metadata, night-config
    3.8.3, maven-artifact 3.8.5, jopt-simple 5.0.4, slf4j-api 2.0.9, Gson 2.10.1, Guava
    32.1.2-jre, commons-lang3 3.14.0 and Mojang logging 1.2.7);
  - resolves `mods/*.jar` through `META-INF/neoforge.mods.toml` (`soulshale-mods::neoforge`),
    checks `modLoader = "javafml"`, required dependencies against the built-in NeoForge
    `21.1.268` / Minecraft `1.21.1` (Maven-style ranges `[21.1.0,)`, `[1.21.1,1.21.2)`), and
    between the resolved mods; reports duplicate ids, missing mods and Forge dependencies;
  - starts a small JVM host (`dev.soulshale.neoforge.host.NeoForgeHost`) with the pinned jars
    and the Java opens SecureJarHandler needs; the host first runs the **real FML 4.0.45 mod
    discovery pipeline** (`dev.soulshale.neoforge.host.FmlDiscovery`: `ModsFolderLocator`,
    `ModDiscoverer.discoverMods()`, `ModValidator.stage1Validation()` with SecureJarHandler
    ZIP file systems) over `mods/`: it validates `META-INF/neoforge.mods.toml`, mod ids,
    language loaders and dependencies, reports non-fatal warnings (e.g. an old Forge
    `mods.toml`), fails on FML errors and logs `FML discovered N mod(s): <id> <version>
    (<name>)`; the `@@ READY` line carries `fml=N`. The test mod was renamed to the valid FML
    mod id `soulshale_neoforge_test` (hyphens are rejected by FML);
  - after discovery it scans mod class files with ASM for `@Mod` and `@EventBusSubscriber`,
    loads the mod jars in a child class loader, instantiates `@Mod` classes with a real
    `IEventBus` constructor parameter (or a no-argument constructor) and registers
    `@EventBusSubscriber` classes on the bus;
  - posts events through the real `net.neoforged:bus` `EventBus`, so constructor
    `IEventBus.addListener(...)` lambdas and `@SubscribeEvent` listeners both run;
  - is exposed to the server through the `neoforge` plugin: `/neoforge` lists the loaded
    `@Mod` classes, `/neoforge post <eventClass> [arg]` posts an event on the mod event bus and
    replies with its value; on shutdown it sends `shutdown` to the JVM and waits for its exit.
  Tests (`cargo test -p soulshale-neoforge`: 9 unit + 4 integration, including `fml_launch` and
  `official_server`; `-p soulshale-neoforge-layer`: 5 unit + 2 ignored whole-server E2E, passing)
  built a test mod against the real NeoForge annotations/event bus; FML 4.0.45 discovers the same jar (`FML discovered 1 mod(s):
  soulshale_neoforge_test 1.0.0 ...`) and the host replies
  `@@ READY mods=soulshale_neoforge_test@1.0.0:... fml=1` and
  `@@ POST hello+lambda+subscriber` to a posted custom event; the whole-server E2E drives
  `/neoforge` and `/neoforge post dev.soulshale.neoforgertest.ProbeEvent hello` through a real
  `soulshale` server and stops it cleanly.
  - **FML launch probe (`soulshale-neoforge` test `fml_launch`).** A bounded real
    `cpw.mods.bootstraplauncher.BootstrapLauncher` launch with `--launchTarget forgeserver`
    and ModLauncher 11.0.5 + FML 4.0.45 now runs end to end:
    - the runtime manifest also pins and SHA-256-verifies Bootstraplauncher 2.0.2, ASM
      commons/analysis/util 9.10.1, earlydisplay, access transformers, Sponge Mixin
      0.16.4+mixin.0.8.7, Nashorn, JLine, log4j-core/slf4j2-impl and Guava transitives;
    - `build_fml_game_jar` compiles a minimal `module minecraft` with the Mojang-named
      `net.minecraft.server.Main`, and `build_fml_neoforge_stub_jar` builds a minimal built-in
      `neoforge` stub mod (descriptor + `@Mod` class + `NoVizFallback`); the real test mod is
      loaded next to it;
    - ModLauncher transforms the `minecraft` module and invokes `net.minecraft.server.Main.main`;
      the entry point drives FML's real `ModLoader.gatherAndInitializeMods`, which constructs
      both `@Mod` classes through the real FML Java language loader with a real
      `IEventBus` (`net.neoforged.bus.EventBus`) and its listener processes a mod-bus event;
    - the test asserts `ModLauncher 11.0.5`, the FML mod list, `@@ MINECRAFT_MAIN
      module=minecraft`, `@@ FML_TEST_MOD_CONSTRUCTED ...`, `@@ NEOFORGE_STUB_CONSTRUCTED ...`,
      `@@ FML_GATHER_DONE errors=false` and
      `@@ MAIN_MODLIST ... initialized=injected fired=hello+lambda`.
    - Replacing the stub `neoforge` jar with the **real** `neoforge-21.1.268-universal.jar`
      demonstrates the next blocker precisely: FML discovers NeoForge and its nested
      `mixinextras-neoforge`/`coremods` JarJar libraries, logs missing `net.minecraft.*` mixin
      targets and then fails constructing `net.neoforged.neoforge.common.NeoForgeMod` with
      `NoClassDefFoundError: net/minecraft/core/Holder`. That is why a real Mojang-named
      Minecraft class layer is the next required piece before unmodified NeoForge/Create mods.
  - **Official NeoForge 21.1.268 runtime (`SOULSHALE_NEOFORGE_MODE=official`,
    `soulshale-neoforge::official`).** This is the first path that actually loads unmodified
    published NeoForge mods:
    - the plugin pins the official `neoforge-21.1.268-installer.jar`
      (SHA-256 `6e9da1f350ab34b303ebdec2d446389bd176632d84b61f7ba52eb5a80086c8ff`) and downloads
      it into the server cache; the installer itself downloads and hash-checks the Minecraft
      1.21.1 server and the NeoForge/ModLauncher/FML libraries and applies NeoForge's binary
      patches into `<server>/mods/.cache/neoforge/official` (Mojang/NeoForge jars are never
      committed to the repository);
    - the plugin discovers the NeoForge jars in `mods/` without the prototype's strict
      dependency resolver (`resolve::discover_in`: FML resolves dependencies, jar-in-jar
      libraries and `side` rules itself), copies those top-level jars into the install's
      `mods/`, requires the server's `eula.txt` to accept the EULA, writes the install's
      `eula.txt`, sets `server-port` to `SOULSHALE_NEOFORGE_PORT` (default 25565), and starts the
      real server through the installer-generated `win_args.txt`/`unix_args.txt`
      (`BootstrapLauncher --launchTarget forgeserver` with ModLauncher 11.0.5 + FML 4.0.45 and
      the real patched `net.minecraft.*` classes);
    - it waits for the vanilla `Done (...)` line (timeout 240s) and logs
      `NeoForge official: real NeoForge 21.1.268 server ready on port ...`; `/neoforge` lists the
      mods and the server port; on plugin disable it sends `stop` and waits up to 30s for a
      graceful exit;
    - **verified with unmodified Create 6.0.10** (`create-1.21.1-6.0.10.jar`, 19,123,767 bytes,
      SHA-256 `ef87fe5709f1ba1f5b8bb20a2925b5afb4669e178fd6d8bf10c167759eefe37a`): FML's Mod List
      contains `Create 6.0.10 (create)`, `Flywheel 1.0.6 (flywheel)` and
      `Ponder 1.0.82+mc1.21.1 (ponder)` (Flywheel and Ponder load from Create's nested JarJar
      jars), Create logs `Create 6.0.10 initializing! Commit hash:
      ac0c444d9828da3453ae8cc65338e8de063286fb`, `Created 157 recipes which will be injected into
      the game` and `Loaded 1290 recipes` / `1399 advancements`, and the server reaches
      `Done (6.388s)!`; on `stop` it shuts down cleanly. This was checked both by the
      `official_server` integration test with `SOULSHALE_CREATE_JAR=<create jar>` and by the
      `official_server_e2e` whole-server test, where Soulshale's plugin installed/launched the
      official server and `/neoforge` listed
      `create 6.0.10 (Create), soulshale_neoforge_test 1.0.0 (Soulshale NeoForge Test Mod)`;
    - **player gateway (`SOULSHALE_NEOFORGE_TRANSFER`, default on in official mode):** players
      who connect to Soulshale's own port are handed over to the official NeoForge server with a
      vanilla configuration-phase `transfer` packet (`SOULSHALE_NEOFORGE_TRANSFER_HOST`, default
      `127.0.0.1`, port `SOULSHALE_NEOFORGE_PORT`; set `SOULSHALE_NEOFORGE_TRANSFER=off` to
      disable). The plugin intercepts the first configuration `minecraft:custom_payload`
      (`minecraft:brand`, which a NeoForge client treats as a vanilla server and disconnects
      from), holds the connection in configuration, sends `minecraft:transfer` and cancels the
      vanilla brand/`update_enabled_features`; the official install's `server.properties` is
      kept at `accepts-transfers=true` so the client's transfer handshake is accepted, and a
      play-state `PlayerJoin` transfer remains as fallback. The 1.21.1 `transfer` packet was
      also fixed to its real wire shape (host + `VarInt` port only; the 26.4 `properties` list
      caused real 1.21.1 clients to reject it with `found 1 bytes extra`; protocol test
      `transfer_has_only_host_and_port_fields`), which also fixes `/soulshale move_out`, tunnel
      transfers, proxy transfers and plugin `Player::transfer` on 1.21.1;
    - **raw TCP forwarding on Soulshale's own port (`SOULSHALE_FORWARD_TO=host:port`):** when
      set at server start (for example `SOULSHALE_FORWARD_TO=127.0.0.1:25565` matching
      `SOULSHALE_NEOFORGE_PORT`), `soulshale-net` pipes every accepted connection (and tunnel
      connection) byte-for-byte to that target with `tokio::io::copy_bidirectional` instead of
      running the Minecraft protocol (`Connections::set_forward` / `forward_raw`); no client
      transfer, reconnect or second public port is needed. With it, a real NeoForge client with
      Create connected directly to Soulshale's port and joined the official Create world
      (`Connecting to 127.0.0.1, 25610` with no `Transferred to another server`;
      `CreateClient joined the game`). The plugin logs a hint with the exact
      `SOULSHALE_FORWARD_TO` value when the variable is unset; when it is unset the
      configuration-phase transfer gateway above remains the default.
    - **registry/world bridge companion mod (`soulshale_bridge`, built from
      `java/neoforge-bridge/official-bridge`):** the plugin compiles this small Java mod
      (`@Mod("soulshale_bridge")`, no dependency on Create's internals) against the official
      install's libraries and puts it into the official `mods/` next to the user's jars. On
      `ServerStartedEvent` it writes `soulshale-bridge/registry.json` with every registered block,
      item, block entity type, menu, entity type, fluid, attribute, mob effect, recipe type and
      recipe serializer; with unmodified Create 6.0.10 loaded the snapshot has
      `blocks=1703 items=2032 block_entities=158 menus=39 entity_types=139 fluids=15 attributes=34
      mob_effects=39 recipe_types=24 recipe_serializers=42`, of which namespace `create` has
      `blocks=643 items=699 block_entities=114 menus=14 entity_types=9` (including
      `create:cogwheel`, `create:andesite_alloy`, ...). The backend console commands
      `soulshale-bridge place-spawn <blockId>`, `soulshale-bridge dump <from> <to>` (up to 262,144
      blocks) and `soulshale-bridge block <pos> [state]` place/read blocks and write
      `soulshale-bridge/world.json` with block states, block entity type ids and block entity NBT.
      Soulshale's plugin exposes this through `/neoforge registry [namespace]`,
      `/neoforge find <registryId>`, `/neoforge cmd <commandLine>` (writes a console line to the
      official server) and `/neoforge world` (reads `world.json`). The `official_server`
      integration test places `create:cogwheel` in the official world and reads back
      `create:cogwheel[axis=y,waterlogged=false] ... [block_entity=create:simple_kinetic]`; the
      `official_server_e2e` plugin test drives the same flow through
      `/neoforge cmd soulshale-bridge place-spawn create:cogwheel` and `/neoforge world` and gets
      `NeoForge world: minecraft:overworld ... create:cogwheel[...] [block_entity=create:simple_kinetic]`;
    - **native dynamic registry in Soulshale's Rust server (`soulshale-data::dynamic`,
      `/neoforge native ...`).** The bridge snapshot also exports non-Vanilla block state
      properties (`block_properties`), their default state values (`block_default_states`) and
      block entity types (`block_entities_of_blocks`); with Create 6.0.10 that is 506 blocks
      with properties and 214 with a block entity type (158 registered block entity types in
      total). The plugin writes these non-Vanilla entries to `<server>/dynamic-registry.json`;
      after plugin load and before chunk facts/worlds are created, the server builder registers
      each block through `dynamic::register_block_def` with its vanilla-compatible properties,
      default state and block entity type (up to 2048 dynamic blocks, all remaining `u16` state
      ids: `MAX_DYNAMIC_STATES = 65_536 - STATE_COUNT`, 2048 items, 1024 block entity types;
      `STATE_CAPACITY = 65536`, so the chunk global palette uses 16 bits). Property names or
      value sets not present in the generated vanilla `PROPERTIES` table are skipped, so Create
      6.0.10 registers `28891 state(s), 484 block(s) with properties, 114 block entity type(s)`.
      `BlockId::by_name`/`info`/`name`, `BlockState::with_by_name`/`properties`/`value_by_name`,
      `ItemId::by_name`/`info`/`name` and `registry::BLOCK`/`ITEM`/`BLOCK_ENTITY_TYPE` consult
      the dynamic overlay; chunk facts and light facts cover the whole capacity. Dynamic blocks
      are still plain opaque solid full cubes geometrically, but they now carry real state
      properties and a generic block entity. The server logs
      `Dynamic registry: registered 643 block(s) and 699 item(s) from .\dynamic-registry.json
      (28891 state(s), 484 block(s) with properties, 114 block entity type(s))`; `soulshale-data`
      unit tests cover blocks/items and properties/defaults/block entity types.
    - **generic dynamic block entity (`BlockEntity::Dynamic`, `soulshale-game`).** A dynamic
      block whose block entity type was declared gets a `DynamicBlockEntity { kind, data, ticks }`:
      `data` keeps every saved NBT field verbatim (metadata `id`/`x`/`y`/`z` excluded), `ticks`
      is the `soulshale:ticks` counter advanced every game tick by the generic ticker
      `block::dynamic::tick` in block-ticking chunks. NBT load/save, `/data merge`-like
      `load_block_entity_nbt`, runtime state keeping and `is_valid` are wired; reserved
      `soulshale:*` keys are excluded from the "foreign key" preservation so a stale copy cannot
      shadow the live counter or angle on save (regression covered by
      `dynamic_block_entity_ticks_and_keeps_nbt`, which also exercises a forced chunk without
      player tickets). New commands `/neoforge native place <blockState>` (e.g.
      `create:cogwheel[axis=x,waterlogged=false]`), `/neoforge native place at <x> <y> <z>
      <blockState>`, `/neoforge native get`, `/neoforge native be`,
      `/neoforge native be at <x> <y> <z>`, `/neoforge native be merge <snbt>` and
      `/neoforge native item <itemId>` exercise the native Rust world; `native place` also
      force-loads chunk (0,0) so its generic block entity keeps ticking without a player nearby.
      The `official_server_e2e` test with unmodified Create 6.0.10 places the stateful block,
      reads `NeoForge native: (5, 100, 7) is create:cogwheel[axis=x,waterlogged=false]
      (Key(create:cogwheel))`, reads the generic block entity
      `{id:"create:simple_kinetic", ... "soulshale:ticks":4L,components:{}}`, merges `{Source:42}`,
      then observes the live tick counter advance `8 -> 50` over two seconds, and after a
      full Soulshale restart finds the same state, `Source:42`, the block entity id and tick
      count persisted in the Rust world save while the manifest re-registers the dynamic
      entries;
    - **Create kinetic block entities (`create:simple_kinetic` and `create:motor`,
      `block::kinetic`).** Dynamic block entities whose type is `create:simple_kinetic`
      (`create:shaft`, `create:cogwheel`, `create:large_cogwheel`) keep Create's saved kinetic
      fields verbatim (`Speed` float, `Source` `[x, y, z]` int array); a freshly placed one is
      seeded with `Speed: 0.0f`. `create:creative_motor` (`create:motor`) is a source block with
      Create's `ScrollValue` int (default 16) and `facing` state property: its generated speed
      is `convertToDirection(ScrollValue, facing)` (positive for up/south/east, negative for
      down/north/west) and it connects only towards its facing. Every tick an active source
      traverses its connected component and applies Create's `RotationPropagator` rules for
      shafts and cogwheels: aligned blocks transmit speed `1.0`, two small cogwheels with the
      same `axis` adjacent sideways mesh with `-1`, a large cogwheel with a small one gives
      `-2` / `-0.5` (diagonal offset by one in the two axes other than the cog axis), and two
      meshing large cogwheels with perpendicular axes use Create's large-to-large sign rule. All
      reached blocks store `Speed = source_speed * ratio`, `Source = source position` and
      `soulshale:net_tick` (the source's tick counter when last reached); a driverless or
      disconnected block clears its speed/`Source` once its source's speed is zero or the marker
      is stale for more than two ticks (an idle `Speed: 0` block never clears its neighbours).
      The rotation angle advances by Create's `convertToAngular(speed) = speed * 360 / 60 / 20`
      (`speed * 0.3` degrees per tick) in `soulshale:angle`, and `soulshale:ticks` advances in
      every kinetic block entity. Unit tests: `simple_kinetic_entity_drives_axial_neighbours_and_rotates`
      (coaxial driving, perpendicular block ignored, speed change, stop, non-position `Source`
      value kept across merge/tick, NBT save) and `kinetic_network_meshes_cogwheels_and_runs_motors`
      (motor `facing=east` -> shaft -> cogwheel 16, side small cogwheel -16, large cogwheel +8,
      `ScrollValue` 32 propagation, facing away clears the old network). In
      `official_server_e2e` with Create 6.0.10, merging `{Speed:16.0f}` into the cogwheel at
      `(5, 100, 7)` drives the shaft at `(6, 100, 7)` with `Speed:16.0f`, `Source:[I;5,100,7]`
      and angle `9.6 -> 211.2` degrees in two seconds (4.8 degrees/tick); a separate cluster
      places `create:creative_motor[facing=west]` at `(12, 100, 7)`, a shaft at `(11, 100, 7)`,
      cogwheels at `(10, 100, 7)` / `(10, 100, 8)` and a large cogwheel at `(10, 99, 9)` and
      reads `Speed:-16.0f` on the motor and shaft, `Speed:16.0f` on the meshed small cogwheel,
      `Speed:-8.0f` on the large cogwheel, all driven with `Source:[I;12,100,7]`, and after
      restarting Soulshale the probe keeps `Source:42`, the shaft keeps `Speed:16.0f` and the
      large cogwheel keeps `Speed:-8.0f` with its source, angle and tick count in the Rust
      world save;
    - **Create water wheels and stress (`create:water_wheel`, `create:large_water_wheel`,
      `block::kinetic`).** Water wheels are source blocks of their own series with Create's
      saved `FlowScore` int and `Speed` float (seeded with `FlowScore: 0`, `Speed: 0.0f`).
      Every 20 ticks the wheel computes its flow score with Create's
      `WaterWheelBlockEntity.determineAndApplyFlowScore` rules: the small wheel checks its four
      side neighbours perpendicular to its rotation axis (`facing` axis), the large wheel
      (`axis` property, size 2) checks the 12 offsets of `LARGE_OFFSETS`; at each offset the
      flowing fluid's `FluidState.getFlow` vector is masked to the plane perpendicular to the
      wheel axis (water and lava supported through
      `mob::living::fluid_flow`), normalised, rotated 90 degrees around the axis and counted
      when `|dot| > 0.5`. Generated speed is `clamp(FlowScore, -1, 1) * 8 / size` (±8 for the
      small wheel, ±4 for the large one) and drives the network like the motor. The companion
      bridge exports Create's stress metadata (`block_stress_impacts` and
      `block_stress_capacities`) by reflection on `com.simibubi.create.api.stress.BlockStressValues`
      (absent without Create); the manifest and dynamic registry store it, e.g. with Create
      6.0.10 `create:creative_motor` capacity 16384, `create:water_wheel` 32,
      `create:large_water_wheel` 128, machine impacts such as `create:deployer` 4.0 and no
      impact on simple shafts/cogwheels. Kinetic networks write
      `soulshale:stress = Σ impact × |speed|`, `soulshale:capacity = Σ capacity × |source speed|`
      and `soulshale:overstressed` (1 when the source declares a positive capacity and
      stress > capacity); an overstressed network keeps its theoretical `Speed` but stops
      rotating (`soulshale:angle` stays) until the load is removed.
      `overstressed_kinetic_network_stops_rotation` covers stress/capacity/overstress and
      recovery, `water_wheel_offsets_and_speeds_follow_create` covers Create's offsets,
      rotation vector and speed formula, and `water_wheel_without_flow_stays_stopped` places a
      small water wheel with no flowing water (FlowScore 0, Speed 0, shaft stays stopped). In
      `official_server_e2e` the motor-driven network logs
      `"soulshale:stress":0.0f,"soulshale:capacity":262144.0f,"soulshale:overstressed":0b`
      (16384 × 16) and a placed `create:water_wheel[facing=west]` block entity logs
      `{id:"create:water_wheel",...,Speed:0.0f,FlowScore:0,...,"soulshale:overstressed":0b,...}`;
    - **NeoForge client bridge (`java/neoforge-bridge/client-bridge`, client-side companion
      mod).** A tiny Mixin mod for NeoForge 21.1.268 clients that cancels
      `NetworkRegistry.initializeOtherConnection`, marks the connection `ConnectionType.OTHER`
      with an empty payload setup, loads NeoForge's default server configs and installs its
      packet filters, so a NeoForge client with mods (including unmodified Create 6.0.10) can
      connect to Soulshale's native vanilla-protocol server instead of disconnecting with
      `You are trying to connect to a server that is not running NeoForge...`. Verified
      manually with a real NeoForge 21.1.268 + Create 6.0.10 client: without the bridge it
      disconnected as above; with the bridge it logged `Connecting to 127.0.0.1, 25575` and
      `CreateProbe joined the game` and stayed in the native world for over 90 seconds (the
      server logged `CreateProbe ... logged in` / `logged in with entity id ... at (0.5, 63,
      0.5)`); no crash report was produced after loading default server configs. The bridge is
      mod-agnostic.
    - **official client registry id remapping (native server ↔ real modded clients).** The
      official bridge mod (`OfficialBridgeMod`) also exports the official NeoForge registry ids
      of the loaded mods: `official_block_states` (for every non-vanilla block: the official
      default property values and every official state's id from
      `Block.BLOCK_STATE_REGISTRY.getId` with its properties), `official_item_ids`
      (`BuiltInRegistries.ITEM.getId`), `official_block_entity_type_ids` and
      `official_menu_ids`. `register_dynamic_registry` maps every internal dynamic state, item
      and block entity type to its official client id (matching states by the supported property
      values and the official defaults for dropped properties) and logs the mapped counts. On
      the wire, chunks (`PalettedContainer` `Strategy::encode_wire`/`decode_wire`), block updates
      (`block_update`, `section_blocks_update`), entity metadata block states and block
      particles carry official state ids; `ItemStack` (trusted, untrusted/creative and plain
      codecs) carries official item ids, including item ids inside component values
      (`container`, `bundle_contents`, `charged_projectiles`, `pot_decorations` and food's
      `using_converts_to`) at every nesting level, remapped through the component value's
      registry references in both directions; `InstalledRegistries` counts dynamic
      block/item/block-entity entries so component validation accepts dynamic ids in nested
      stacks; block entity update packets carry official block entity type ids. With Create 6.0.10 on NeoForge 21.1.268 the server logs `28891 client state
      id(s), 699 item id(s), 114 block entity type id(s) mapped`; `official_server_e2e` asserts
      that line and checks the manifest's official tables (643 blocks, 699 items, 114 block
      entity types, `create:cogwheel` 6 states, `create:andesite_alloy` item id 1538,
      `create:simple_kinetic` block entity id 46). Manually verified with the real NeoForge
      21.1.268 + unmodified Create 6.0.10 client and the client bridge on a native server:
      placed `create:cogwheel[axis=x,waterlogged=false]` and `create:fluid_pipe` render with
      their Create models in daylight (F3 targeted block shows `create:cogwheel` `axis: x`
      `waterlogged: false` and `create:fluid_pipe` with its connection properties);
      right-clicking a cogwheel with andesite alloy in hand keeps it a `create:cogwheel`
      (previously the click's `block_update` sent the raw internal state id, which the official
      client decoded as `create:encased_fluid_pipe`; `BlockUpdate` now remaps through
      `#[field(remap = "block_state")]`); `/give @s create:andesite_alloy` shows the Create
      item; a client-sent creative `set_creative_mode_slot` with the official id of
      `create:fluid_pipe` is decoded to the internal item, placed and rendered as
      `create:fluid_pipe`; `/give @s minecraft:shulker_box[minecraft:container=[{slot:0b,item:{id:"create:andesite_alloy",count:1b}}]]`
      is decoded by the real client with the nested Create item intact (`client.log`:
      `[soulshale_client] dump slot 0: minecraft:shulker_box x1` and
      `[soulshale_client] dump container item: create:andesite_alloy x1`). Dynamic placeholder
      states are non-occluding with zero light
      dampening, so their models receive light instead of being blacked out by an opaque
      full-cube placeholder.
    - **mod jar recipes, item tags and conditions (native).** `soulshale-datapack`'s
      `mod_data` loader reads `data/<ns>/recipe/**.json` and `data/<ns>/tags/item/**.json` from
      `mods/*.jar` plus the extra jars listed in `<server>/mod-packs.json` (the NeoForge layer
      plugin writes NeoForge's `neoforge-21.1.268-universal.jar`, which defines the common `c:`
      tags; `minecraft:` recipes inside it are skipped because the Vanilla pack provides them),
      and collects the declared mod ids from `META-INF/neoforge.mods.toml` / `fabric.mod.json`
      (including nested JarJar jars). The server merges the mod item tags into the data packs'
      item tags (nested `#tag` entries, `replace`, unknown optional entries skipped), evaluates
      `neoforge:conditions` (`neoforge:mod_loaded`, `not`, `tag_empty`, `item_exists`, `true`,
      `false`; recipes for absent mods are skipped), and loads the mod recipes whose serializer
      is implemented: the 1.21.1 Vanilla recipe types and Create's standard processing types
      (`create:milling`, `create:crushing`, `create:pressing`, `create:compacting`,
      `create:mixing`, `create:deploying`, `create:haunting`, `create:splashing`,
      `create:cutting`, `create:item_application`) into `Recipes::create_processing`
      (multi-ingredient recipes keep their
      ingredient lists; compacting/mixing flag fluid ingredients via `has_fluid` and record
      `heat_requirement` as `HeatRequirement`, deploying records `keep_held_item`, so fluid
      recipes load but never match; heated recipes match when the basin's blaze burner
      (`HeatLevel`) satisfies the requirement); the
      recipe book
      and `update_recipes` include the Vanilla-format ones, with official client item ids
      remapped on the wire for ingredients and results. With Create 6.0.10 + NeoForge 21.1.268
      the native server logs `Mod recipes: loaded 1347 of 1347 supported recipe(s) from 2 jar(s)
      [create-1.21.1-6.0.10.jar, neoforge-21.1.268-universal.jar]; 0 failed, 22 skipped with
      unsupported serializer(s) (create:emptying 2, create:filling 10, create:item_copying 1,
      create:mechanical_crafting 4, create:sandpaper_polishing 1, create:sequenced_assembly 3,
      create:toolbox_dyeing 1), 515 skipped by conditions` and `Loaded 1549 crafting, 136
      cooking, 577 stonecutter and 33 smithing recipes`; the 22 skipped are Create's processing
      serializers not implemented yet (`create:filling`, `create:emptying`,
      `create:mechanical_crafting`, `create:sequenced_assembly`, ...). Verified with the real NeoForge
      21.1.268 + Create 6.0.10 client: the recipe manager receives 2295 recipes (1290 Vanilla +
      1005 Create) and returns `create:crafting/kinetics/cogwheel` -> `create:cogwheel x1`,
      `.../gearshift` -> `create:gearshift x1` (using `c:dusts/redstone` from NeoForge's jar),
      `.../clutch` -> `create:clutch x1`, `.../fluid_pipe` -> `create:fluid_pipe x4`,
      `.../shaft` -> `create:shaft x8`; `official_server_e2e` asserts the mod recipe log lines,
      the recipe summary and `mod-packs.json`.
    - **mod jar block loot tables (native).** `mod_data` also reads every non-`minecraft:`
      `data/<ns>/loot_table/**.json` from the mod jars (Create 6.0.10 ships 640 block tables);
      `LootTables::add_tables` parses them with the same loot parser as the Vanilla packs,
      including `survives_explosion`, `block_state_property`, `match_tool`, `explosion_decay`,
      `set_count`, `copy_name`, `apply_bonus` and `copy_components` (unknown component ids such
      as Create's `create:toolbox_uuid` are skipped so the block item itself still drops), and
      the block index now covers registered dynamic mod block ids (`create:blocks/<path>`).
      `neoforge:conditions` on mod tables are evaluated; unsupported mod tables are logged and
      counted as failed instead of being added to the fatal `broken` list, so one mod's
      unsupported loot feature cannot stop the server from loading. Verified by the `mod_data`
      jar-path test (top-level and nested loot table paths, `minecraft:` copies skipped), the
      `mod_loot_tables_drop_dynamic_block_items` test (dynamic block/item drops from its table,
      a broken table counted without entering `broken`, a duplicate id ignored), by
      `official_server_e2e` with Create 6.0.10 (`Mod loot tables: loaded 640 of 640 table(s)
      from 3 jar(s) ...; 0 failed, 0 skipped by conditions, 0 already loaded`), and with the
      real NeoForge 21.1.268 + Create 6.0.10 client: `/setblock 11 81 5
      create:cogwheel[axis=x,waterlogged=false]` followed by `/setblock 11 81 5 minecraft:air
      destroy` spawned an item entity whose `/data get entity` reads `Item: {count: 1,
      id: "create:cogwheel"}`; screenshot `loot_drop.png`).
    - **Create millstone processing (native).** `create:millstone` is simulated in the native
      kinetic network (`soulshale-game/src/block/create_machine.rs`): its block entity type
      `create:millstone` runs the kinetic ticker plus the millstone ticker, has a shaft only
      towards its bottom (a motor/shaft below drives it, one above or beside does not), and
      stores Create's NBT (`Speed`, `Source`, `Timer`, `InputInventory` size 1,
      `OutputInventory` size 9 as NeoForge `ItemStackHandler` compounds) so the unmodified
      Create client renders it and `data get block` shows the same fields. Driven at speed 16
      it processes a `create:milling` recipe from the game data (processing speed
      `clamp(|speed| / 16, 1, 512)` per tick, default processing time 100 ticks, chance-based
      results, crafting remainders, `ItemHandlerHelper.insertItemStacked` merging), stops
      while any output slot holds 64 items, returns the output inventory to a player using it
      with an empty hand, and accepts items dropped onto it when a milling recipe matches the
      input. Verified by the unit test
      `millstone_processes_milling_recipes_when_driven_from_below` (motor below, stone ->
      cobblestone in 10 ticks, output taken, motor above does not drive), by
      `official_server_e2e` (Create's `create:milling/clay`: clay -> 4 clay balls with
      `Speed:16.0f`, `Source:[I;5,99,7]`), and with the real NeoForge 21.1.268 + Create 6.0.10
      client: a motor below a `create:millstone` produced `{count: 4, Slot: 0, id:
      "minecraft:clay_ball"}` in `OutputInventory` while the client rendered the millstone
      without block entity errors.
    - **Create mechanical press, depot and basin (native).** `soulshale-game/src/block/create_press.rs`
      simulates `create:mechanical_press`, `create:depot` and `create:basin`. The press joins
      the kinetic network (rotation axis and shaft faces along its horizontal `facing` axis,
      stress impact 8 from the exported registry values) and stores Create's
      `PressingBehaviour` NBT (`Running`, `Mode` 0/1/2, `Finished`, `Ticks`) next to `Speed` and
      `Source`; its cycle ticks `Ticks` by `lerp(clamp(|speed| / 512, 0, 1), 1, 60)` per tick
      from 0 to 120 (applies the recipe) and 240 (finishes), syncing block entity updates at
      start, apply (with `ParticleItems`) and finish. Two blocks below the press: a depot
      starts `Mode` 1 and its held item is pressed by a `create:pressing` recipe (a single item
      is replaced in place; a larger stack loses one item and results go into `OutputBuffer`);
      a basin starts `Mode` 2 and its `InputItems` are matched as a whole by a
      `create:compacting` recipe (one item per ingredient, rolled results into `OutputItems`),
      refusing to consume when the output inventory has no room. Item entities resting in the
      block directly below the press are pressed in `Mode` 0 (the whole stack at once when its
      count is 1, otherwise one item per cycle and results are spawned as item entities). The
      depot stores `HeldItem` (a `TransportedItemStack` compound with the `Item` stack, belt
      position 0.25 after hand placement and 0.5 after pressing) and an 8-slot
      `OutputBuffer` (`ItemStackHandler` NBT), takes items dropped onto it while empty, and a
      player using its top face swaps the held item and picks up the buffer; a basin stores
      9-slot `InputItems`/`OutputItems` (`ItemStackHandler` NBT), takes items dropped into it
      and gives every input and output item to an empty-hand use. Verified by the unit test
      `press_processes_pressing_on_depot_and_compacting_in_basin` (motor beside the press
      facing west/east: sugar cane -> paper on a depot in `Mode` 1, nine snow blocks -> ice in a
      basin in `Mode` 2, pickup of both), by `official_server_e2e` with Create 6.0.10 (depot
      `HeldItem` sugar cane replaced by `minecraft:paper`; basin `InputItems` snow blocks
      consumed into `OutputItems` `minecraft:ice`; both presses show `Speed:16.0f`,
      `Source:[I;4,102,7]` and `Mode:1`/`Mode:2`), and with the real NeoForge 21.1.268 +
      Create 6.0.10 client: `/data merge block` placed held/input items, the press ran and the
      client read `HeldItem: {Item: {count: 1, id: "minecraft:paper"}, Pos: 0.5f, ...}` on the
      depot and `OutputItems: {Size: 9, Items: [{count: 1, Slot: 0, id: "minecraft:ice"}]}` on
      the basin, with `Speed: 16.0f`, `Finished: 1b`, `Mode: 1`/`2` on the presses and no
      block entity errors (screenshots `press_night.png`, `press_close.png`).
    - **Create crushing wheels (native).** `soulshale-game/src/block/create_crusher.rs` simulates
      `create:crushing_wheel` (kinetic, `axis` rotation axis and shafts both ways along it,
      stress impact 8) and the invisible `create:crushing_wheel_controller` gap block. Two wheels
      of the same axis with one block between them along a perpendicular direction place the
      controller in the gap (`CrushingWheelBlock.updateControllers`): `facing` is computed from
      `axis × direction × sign(speed) × axisDirection` (down for an axis-x pair along z spinning
      toward each other), and the controller block entity's `Speed` is `|wheel speed| / 50`
      while both wheels spin in opposite directions, 0 otherwise. A stopped/missing partner
      wheel removes the controller and drops its contents. The controller stores Create's
      `CrushingWheelControllerBlockEntity` NBT (`Speed`, `Inventory`: a 32-slot
      `ProcessingInventory` with `Items`, `Size`, `ProcessingTime`, `RecipeTime`,
      `AppliedRecipe`): an item entity resting in the gap is taken into slot 0 when it matches
      a `create:crushing` recipe (falling back to `create:milling`, like `findRecipe`), the timer
      drops by `clamp(crushingspeed * 4 / factor, 0.25, 20)` per tick (`factor` is `log2(count)`
      for a fresh stack and 1 after applying), the recipe is rolled into slots 1.. when the
      timer drops below 20 (crafting remainder included), and when it reaches 0 the results are
      inserted into a depot below (or below and one block along a horizontal `facing`) or
      ejected as item entities below the controller. Verified by the unit test
      `crushing_wheels_crush_items_between_them_into_a_depot` (motor-driven axis-z wheels:
      controller placed with `facing=down` and `Speed` 0.32, cobblestone item entity crushed
      into gravel on a depot below, `create:milling` fallback clay -> 4 clay balls, breaking a
      wheel removes the controller), by `official_server_e2e` with Create 6.0.10 (`get` reports
      `create:crushing_wheel_controller[facing=down]`, merged gravel in `Inventory` is crushed
      by `create:crushing/gravel` into `HeldItem` sand on the depot at (5, 99, 7), controller
      ends with `Speed:0.32f`, `Items:[]`), and with the real NeoForge 21.1.268 + Create 6.0.10
      client (`/data get block` reads `HeldItem: {Item: {count: 1, id: "minecraft:sand"}, Pos:
      0.5f, ...}` on the depot and `Speed: 0.32f`, `Inventory: {AppliedRecipe: 0b,
      ProcessingTime: 0.0f, RecipeTime: 0.0f, Size: 32, Items: []}` on the controller, which
      renders both wheels, motors and the controller without block entity errors; screenshots
      `crush_client.png`, `crush_data.png`).
    - **Create mechanical mixer (native).** `soulshale-game/src/block/create_mixer.rs`
      simulates `create:mechanical_mixer`: a vertical kinetic block (rotation axis Y, no shaft
      faces, stress impact 4) that meshes as Create's `ICogWheel` small cog with adjacent
      cogwheels on the same axis (the kinematic rules generalise small-cog meshing to the
      mixer), requires Create's MEDIUM speed level (`|speed| >= 20`) and stores
      `MechanicalMixerBlockEntity`'s NBT (`Running`, `Ticks`, plus `Speed`/`Source`; the
      runtime `processingTicks` lives under the server-only `soulshale:mixer_processing` key).
      With a basin two blocks below it lowers the whisk to `Ticks` 20, computes
      `processingTicks = max(1, 1 + log2((int)(512 / |speed|)) * ceil(processing_time / 100 * 15))`,
      counts it down one per tick and applies the basin's `create:mixing` recipe (one item per
      ingredient consumed, rolled results into the basin's output inventory); the same recipe
      continues immediately when the basin still matches it, otherwise the whisk retracts to
      40 ticks and the cycle resets. When no `create:mixing` recipe matches, the basin falls
      back to shapeless crafting recipes with more than one ingredient (Create's
      `allowShapelessInMixer`, skipping `_manual_only` recipe ids and square recipes the press
      compresses — 4 or 9 ingredients accepting the same items, `canCompress`): the processing
      factor uses Create's default duration 100, and applying consumes one item per ingredient,
      inserting the result and the crafting remainders into the basin's output inventory
      (`find_basin_shapeless` / `apply_mixing_on_basin`). Verified by the unit test
      `mechanical_mixer_mixes_basin_recipes_at_medium_speed` (motor ScrollValue 32 -> cogwheel
      -32 -> mixer +32, andesite + iron nugget -> diorite, `Ticks` held at 20 while processing,
      retraction to `Running:0`/`Ticks:0`; a `heated` recipe is skipped; ScrollValue 16 ->
      speed 16 does not start the mixer), by the unit test
      `mechanical_mixer_crafts_shapeless_recipes` (3 paper + 1 leather -> `minecraft:book`,
      while a `_manual_only` paper pair and a 4-oak-plank square recipe are skipped), by
      `official_server_e2e` with Create 6.0.10 (mixer
      at (5, 102, 7) driven through a y-axis cogwheel by a motor facing down with
      `{ScrollValue:32}`, `create:mixing/andesite_alloy` turning basin andesite + iron nugget
      into `OutputItems` `create:andesite_alloy` x1 with `InputItems` empty, mixer
      `Speed:32.0f`, `Source:[I;6,103,7]`; and the vanilla shapeless `minecraft:book` recipe
      from 3 paper + 1 leather on the basin at (5, 100, 7) with `InputItems` empty), and with
      the real NeoForge 21.1.268 + Create 6.0.10
      client (`/data get block` reads `OutputItems: {Items: [{count: 1, Slot: 0, id:
      "create:andesite_alloy"}], Size: 9}` on the basin and `Speed: 32.0f`, `Source: [I; 9, 93,
      3]`, `Running: 0b`, `Ticks: 0` on the mixer, rendered without block entity errors;
      screenshots `mixer_client.png`, `mixer_data.png`; shapeless crafting: basin at
      (11, 81, 2) reads `OutputItems: {Items: [{count: 1, Slot: 0, id: "minecraft:book"}],
      Size: 9}` with `InputItems` empty while the mixer at (11, 83, 2) reads `Speed: 32.0f`,
      `Source: [I; 10, 84, 2]`, `Running: 0b`, `Ticks: 0`; screenshot
      `mixer_shapeless_client.png`).
    - **Create blaze burner and basin heat (native).** `soulshale-game/src/block/create_blaze.rs`
      simulates `create:blaze_burner` (block entity `create:blaze_heater`): it stores Create's
      `fuelLevel` (0 NONE, 1 NORMAL, 2 SPECIAL), `burnTimeRemaining`, `isCreative` and passes
      `Goggles`/`TrainHat` through. `tick_blaze` burns one tick of fuel per tick and downgrades
      spent `SPECIAL` fuel to `NORMAL` with 5000 ticks left (otherwise `NONE` with 0). The heat
      a burner provides to a basin directly above it follows `BlazeBurnerBlockEntity.getHeatLevel`:
      `SPECIAL` is `SEETHING`, `NORMAL` is `FADING` below 125 ticks and `KINDLED` otherwise,
      `NONE` is `SMOULDERING`, `isCreative` counts as `SEETHING`. `HeatLevel.satisfies`
      implements `HeatCondition.testBlazeBurner`: `heated` needs at least `fading`,
      `superheated` needs `seething`; `Recipes::find_processing_inputs_with_heat` applies it
      to basin mixing and compacting (`create_press::basin_heat`). Right-clicking the burner
      with a fuel item (`try_insert_fuel`, `BlazeBurnerBlock.useItemOn` / `tryUpdateFuel` for
      a real player) accepts `create:blaze_cake` as `SPECIAL` fuel (3200 ticks) and furnace
      fuels from the recipe fuel table as `NORMAL` with their burn time: no downgrade,
      refilling at 500 ticks or less, `NORMAL` top-up up to 10000 ticks for a real player,
      one item consumed unless the player is creative. Verified by the unit test
      `heat_requirement_matches_only_with_enough_blaze_burner_heat` and
      `blaze_burner_heats_basin_and_burns_fuel` (cold burner skips the heated recipe; a
      kindled burner mixes heated copper + gold -> 2 gold ingots; fuel tick-down and
      `SPECIAL -> NORMAL 5000`; blaze cake insertion, overflow and creative rules), by
      `official_server_e2e` with Create 6.0.10 (blaze burner at (5, 99, 7) below the basin at
      (5, 100, 7) with `{fuelLevel:1,burnTimeRemaining:5000}` turns `c:ingots/copper` +
      `c:ingots/zinc` into 2 `create:brass_ingot` through `create:mixing/brass_ingot`), and
      with the real NeoForge 21.1.268 + Create 6.0.10 client (creative player right-clicks
      the burner at (11, 80, 2) with coal: the burner reads `fuelLevel: 1`,
      `burnTimeRemaining: 241` after burning down; the basin at (11, 81, 2) reads
      `OutputItems: {Items: [{count: 1, Slot: 0, id: "minecraft:book"}, {count: 2, Slot: 1,
      id: "create:brass_ingot"}], Size: 9}`, `InputItems` empty; screenshot
      `blaze_client.png`). Not simulated: sounds, particles, goggles/train hat, creative
      blaze cake heat cycling (a creative burner counts as `SEETHING`), flint-and-steel
      lighting to `create:lit_blaze_burner`, deployer/fake-player feeding without overflow,
      Create's `regular_blaze_burner_fuels` data map/tags (furnace fuel table only), and the
      orange blast/heat range overlays; the client renders the burner in its default
      `blaze=none` state because Create's `blaze` property is outside the Vanilla
      `PROPERTIES` table (the heat stays server-side).
    - **Create deployer (native).** `soulshale-game/src/block/create_deployer.rs` simulates
      `create:deployer`: a directional kinetic block (`facing`, rotation axis from the default
      `axis_along_first=true` mapping of `DirectionalAxisKineticBlock` — facing X -> axis Y,
      facing Y/Z -> axis X, shafts along that axis, stress impact 4) storing Create's
      `DeployerBlockEntity` NBT (`State` 0 waiting / 1 expanding / 2 retracting, `Mode` 0 punch
      / 1 use, `Timer`, `Powered`, `HeldItem` mirrored as the fake player's `Inventory` list,
      `Overflow`, `Fistbump`, `Reach`). Driven, it runs the arm cycle with `Timer` 1000 and
      `timerSpeed = (int) clamp(|speed * 2|, 8, 512)` per tick: waiting -> expanding (1000) ->
      activate + retracting (1000) -> waiting (500). A downward-facing deployer deploys onto
      the depot two blocks below (`BeltDeployerCallbacks`): `create:deploying` recipes match the
      depot's held item (ingredient 1) and the deployer's held stack (ingredient 2), one target
      item becomes the rolled results (a single item replaced in place, a larger stack loses
      one item and results go to `OutputBuffer`), and the held stack is consumed unless
      `keep_held_item` is true (tools such as axes keep their item). Clicking the deployer's
      front face swaps the clicked stack with its held item (`DeployerBlock.useItemOn`).
      Verified by the unit test `deployer_deploys_held_items_onto_depot_items` (motor-driven
      downward deployer: stone + oak planks -> stone bricks with the planks consumed, copper
      block + iron axe -> cut copper with the axe kept, front-face swap, Create NBT fields
      present), by `official_server_e2e` with Create 6.0.10 (`create:deploying/cogwheel`:
      `create:shaft` on the depot at (5, 100, 7) + oak planks in the deployer at (5, 102, 7)
      become `HeldItem` `create:cogwheel` x1 on the depot; deployer ends with `State:2`,
      `Timer:904`, `HeldItem:{}`, `Inventory:[]`, `Speed:16.0f`, `Source:[I;4,102,7]`), and with
      the real NeoForge 21.1.268 + Create 6.0.10 client (`/data get block` reads `create:cogwheel`
      on the depot and `Mode: 1`, `State: 0`, `Timer: -12`, `Speed: 16.0f`, `Source: [I; 7, 92,
      8]`, `HeldItem: {}`, `Inventory: []`, `Reach: 0.75f` on the deployer, rendered without
      block entity errors; screenshots `deployer_client.png`, `deployer_data.png`).
    - **Create item application (native).** `soulshale-game/src/block/create_application.rs`
      simulates `create:item_application` recipes (e.g. andesite/copper/brass casing from
      stripped logs or stripped wood + alloy/ingots): a recipe matches when the target block's
      item (`BlockItem`; dynamic blocks use their same-name item whose block is the block)
      matches the first ingredient and the held stack the second. The first result is rolled;
      as a block item it becomes the new block's default state with matching properties copied
      from the old state (`BlockHelper.copyProperties`), else air; the old block is destroyed
      without drops and remaining results pop as items
      (`ItemApplicationRecipe.getRollableResultsExceptBlock`). Manual right-click on a block
      (`ManualApplicationRecipe.manualApplicationRecipesApplyInWorld`, before block/item use)
      and a deployer's USE mode world interaction on the block two blocks in front consume one
      held item unless the user is creative or the recipe has `keep_held_item` (crafting
      remainder replaces an emptied stack or pops). A deployer also applies these recipes to a
      depot's held item (`ManualApplicationRecipe.asDeploying`: the stripped log item on a
      depot becomes the casing item). Verified by the unit test
      `item_application_converts_blocks_manually_and_with_deployer` (dynamic stripped log
      `axis=z` becomes a dynamic casing manually for 1 alloy and free in creative mode; a
      motor-driven downward deployer converts a world block two blocks below and converts a
      stripped log item on a depot, consuming its held alloy), by `official_server_e2e` with
      Create 6.0.10 (deployer at (3, 94, 7) facing down with `create:andesite_alloy` turns the
      `minecraft:stripped_oak_log` at (3, 92, 7) into `create:andesite_casing` via
      `create:item_application/andesite_casing_from_log`; `native get at` reads
      `create:andesite_casing`, the deployer's held alloy is consumed), and with the real
      NeoForge 21.1.268 + Create 6.0.10 client (creative player at (11.5, 81, 6.5) holding an
      andesite alloy right-clicks the stripped oak log at (11, 81, 5); the late
      `execute if block 11 81 5 create:andesite_casing run say casing_applied` prints
      `[CreateProbe] casing_applied` and the screenshot shows the andesite casing;
      `application_client.png`). Not simulated: the copper break sound, Create's casing
      advancements and tool durability damage for damageable held items.
    - **Create mechanical saw (native).** `soulshale-game/src/block/create_saw.rs` simulates
      `create:mechanical_saw` (block entity `create:saw`): a directional kinetic block
      (`facing`; horizontal facing turns around the facing axis with a shaft only on its back,
      vertical facing around axis X with shafts on both sides, stress impact 4) storing Create's
      `SawBlockEntity` NBT (`Inventory`: a 32-slot `ProcessingInventory` with `Items`, `Size`,
      `ProcessingTime`, `RecipeTime`, `AppliedRecipe`; `RecipeIndex`; transient `PlayEvent`). An
      upward-facing saw takes one item from a falling stack (`bulkCutting=false` slot limit 1)
      and starts a recipe from the matching `create:cutting` and Vanilla `stonecutting` recipes
      (`RecipeIndex` incremented before picking, `ProcessingTime = duration * max(1, count / 5)`,
      duration 50 for stonecutting). `ProcessingTime` drops by `clamp(|speed| / 24, 1, 128)`
      per tick; below 5 ticks the recipe is applied (cutting rolls per item, stonecutting
      produces its result, `ItemHelper.addToList` merging, crafting remainder) into slots 1..,
      the timer becomes 20 for the ejection phase, and at 0 the results are inserted into a
      depot in the item movement direction (`getItemMovementVec` with `axis_along_first=true`:
      north for positive speed, south for negative) or dropped as item entities. An empty-hand
      use of an upward saw takes all items out (`take_all`). Verified by the unit test
      `mechanical_saw_cuts_items_and_inserts_results_into_depot` (motor-driven upward saw:
      stack of two oak logs gives one item to the saw and leaves one on the entity; custom
      `create:cutting` oak log -> 2 planks (40 ticks) and Vanilla `stonecutting` stone -> 2
      stone slabs (50 ticks) both land in the depot at z-1; `take_all` returns the inserted
      log), by `official_server_e2e` with Create 6.0.10 (saw at (5, 100, 7) facing up driven
      by a creative motor with `{ScrollValue:64}`, merged `create:andesite_alloy` at
      `ProcessingTime:-1.0f` yields 4 `create:andesite_bars` on the depot at (5, 100, 6) via
      `create:andesite_bars_from_andesite_alloy_stonecutting`; saw ends with
      `Inventory:{Items:[],Size:32,ProcessingTime:-1.0f,...}`, `RecipeIndex:1`,
      `Speed:64.0f`, `Source:[I;4,100,7]`), and with the real NeoForge 21.1.268 + Create 6.0.10
      client (`/data get block` reads `Item: {count: 4, id: "create:andesite_bars"}` on the
      depot and `Speed: 64.0f`, `Source: [I; 7, 90, 12]`, `RecipeIndex: 1`, `Inventory:
      {AppliedRecipe: 0b, ProcessingTime: -1.0f, RecipeTime: 0.0f, Size: 32, Items: []}` on the
      saw, rendered without block entity errors; screenshots `saw_client.png`, `saw_data.png`).
    - **Create encased fan (native).** `soulshale-game/src/block/create_fan.rs` simulates
      `create:encased_fan` (block entity `create:encased_fan`): a directional kinetic block
      (`facing`, rotation axis = facing axis with a shaft only on the back face, stress
      impact 2) with no saved fields beyond Create's kinetic `Speed`/`Source`. While rotating
      it scans an air current along `facing` up to `lerp(clamp(|speed| / 256, 0, 1), 3, 20)`
      blocks through air, fluids, fire/campfires, blaze burners, depots and basins, stopping
      at other blocks; catalyst blocks along the current choose the processing type:
      `minecraft:soul_fire`, `minecraft:soul_campfire` or `create:lit_blaze_burner` give
      `create:haunting`, water (`minecraft:water` or a water fluid state) gives
      `create:splashing`. A depot's `HeldItem` carries Create's `FanProcessingType` and
      `FanProcessingTime` (`TransportedItemStack` fields); a new type starts the timer at
      `1 + 150 * ((count - 1) / 16 + 1)` (`fanProcessingTime` default 150) or -1 when no
      matching `create:splashing`/`create:haunting` recipe exists, ticks down once per tick
      and then applies the recipe to the whole stack (`RecipeApplier.applyRecipeOn`: one roll
      per item, results merged with `ItemHelper.addToList`, plus the input's crafting
      remainder); the first result becomes the held item and the rest go into the depot's
      `OutputBuffer`. Item entities in the current column carry Create's persistent
      `CreateData.Processing.{Type,Time}` in their custom `data` compound and, when the timer
      runs out, become the first result with extra results spawned at the same position.
      Verified by the unit test `encased_fan_haunts_and_splashes_depot_and_item_entity`
      (motor-driven fan facing east: soul campfire catalyst haunts sweet berries into glow
      berries on a depot; water catalyst splashes ice into packed ice on the depot and on an
      item entity; timer `FanProcessingTime: -1` and `FanProcessingType: "create:haunting"`
      stay on the processed depot item as in Create), by `official_server_e2e` with Create
      6.0.10 (fan at (3, 100, 7) facing east driven by a creative motor at (2, 100, 7),
      soul campfire at (4, 100, 7), depot at (5, 100, 7) merged with `minecraft:sweet_berries`
      becomes `minecraft:glow_berries` with `FanProcessingType: "create:haunting"`,
      `FanProcessingTime: -1`; fan block entity ends with `id: "create:encased_fan"`,
      `Speed: 16.0f`, `Source: [I; 2, 100, 7]`, `stress: 32.0f`), and with the real NeoForge
      21.1.268 + Create 6.0.10 client (`/data get block` reads
      `Item: {count: 1, id: "minecraft:glow_berries"}` with `FanProcessingType: "create:haunting"`,
      `FanProcessingTime: -1` on the depot and `Speed: 16.0f`, `Source: [I; 7, 81, 4]`,
      `stress: 32.0f` on the fan, rendered without block entity errors; screenshots
      `fan_visual.png`, `fan_client.png`).
    - **Create kinetic transmission (native).** `kinetic.rs` also simulates `create:clutch`,
      `create:gearshift` and `create:gearbox` (block entities `create:clutch`,
      `create:gearshift`, `create:gearbox`): their `powered` state tracks
      `Level.hasNeighborSignal` each tick (Create's `ClutchBlock`/`GearshiftBlock.neighborChanged`
      rule, checked in the kinetic tick because dynamic blocks have no vanilla neighbour-update
      hook) and the kinetic traversal applies Create's `RotationPropagator.getAxisModifier`
      rules with the direction back to the driving neighbour: a powered clutch blocks rotation
      past its input side (`0` on the driven-out side while its input side keeps the source
      speed), a powered gearshift inverts it (`-1`), and a gearbox (shafts on the four faces
      perpendicular to its `axis`) passes the gearbox axis-sign factors to its sides. Verified
      by the unit test `kinetic_transmission_clutch_gearshift_and_gearbox` (motor-driven +16:
      unpowered clutch passes +16; a redstone block above sets `powered=true` and the output
      shaft clears to 0 / no source while the clutch keeps 16; the powered gearshift gives -16
      and removing the redstone block restores +16; a gearbox with `axis=y` and the motor on its
      west face gives east -16, north -16 and south +16), by `official_server_e2e` with Create
      6.0.10 (motor at (2, 95, 7), clutch/gearshift/gearbox at (3, 95, 7), shaft at (4, 95, 7),
      redstone block at (3, 96, 7), gearbox output shafts at (3, 95, 6) and (3, 95, 8) reading
      -16 and +16), and with the real NeoForge 21.1.268 + Create 6.0.10 client (`/data get
      block` reads `Speed: -16.0f`, `Source: [I; 7, 81, 5]` on the shaft behind the powered
      gearshift and `Speed: 16.0f` on the gearshift; after replacing it with a gearbox the
      gearbox reads `Speed: 16.0f`, the east shaft `Speed: -16.0f` and the south shaft
      `Speed: 16.0f`, all with `Source: [I; 7, 81, 5]`; screenshots `transmission_client.png`,
      `transmission_gearbox.png`, `transmission_gearbox_data.png`).
    - **verified with real clients:** the `official_server_e2e` test connects a protocol client
      to Soulshale's port and asserts the configuration-phase `Transfer` packet targets
      `127.0.0.1:<official_port>`, then restarts the server with `SOULSHALE_FORWARD_TO` and
      asserts a status ping on Soulshale's port is answered by the official NeoForge server
      (`Soulshale NeoForge runtime` MOTD, not Soulshale's own). Manually (not part of cargo), a
      real 1.21.1 vanilla client connected to Soulshale's gateway port received
      `Transferred to another server`, reconnected to the official port and got NeoForge's
      `You are trying to connect to a server that is running NeoForge...` message; a real
      NeoForge 21.1.268 client with unmodified Create 6.0.10 (Flywheel + Ponder via Create's
      JarJar jars) connected to the Soulshale gateway port, transferred to the official server
      and joined the Create-loaded world; with `SOULSHALE_FORWARD_TO` the same NeoForge client
      joined the official Create world directly through Soulshale's port without a transfer;
    - **limits:** the native dynamic registry gives foreign blocks/items their identity,
      compatible vanilla state properties, placement/persistence and a generic ticking block
      entity in Soulshale's Rust world, with a kinetic subset for Create's `create:simple_kinetic`
      blocks, the creative motor, small/large water wheels, clutch, gearshift and gearbox
      (Create's shaft/cogwheel meshing ratios and `Speed`/`Source` fields, motor
      `ScrollValue`/`facing`, water wheel flow-score offsets and speed formula,
      stress/capacity/overstress from Create's exported values, `convertToAngular` rotation
      angle and stale-network clearing, clutch/gearshift `powered` from neighbouring redstone
      signals, and gearbox axis-sign factors), but on the server dynamic
      blocks are still generic full-collision placeholder cubes (non-occluding and without light
      dampening so light passes through and models are lit) without native Create shapes,
      rotation speed controllers, chain drives, sequenced gearshifts, other Create block entity
      types (only the millstone, the mechanical press with depot and basin, the crushing wheels
      with their controller, the mechanical mixer, the deployer, the mechanical saw and the
      encased fan are implemented; the spout is not), hopper/funnel/chute/mechanical
      arm interactions with them, mobile-entity crushing by the crushing wheels (only item
      entities resting in the gap are crushed, and the controller's `valid` state property is
      not in the Vanilla `PROPERTIES` table so the internal state keeps only `facing` while the
      controller's `Speed` carries validity and the client remap uses the official default
      `valid=true`), native menus, Create's remaining
      processing recipes (the encased fan runs only `create:haunting` and `create:splashing`
      with the core catalyst blocks and water, without the blasting/smoking types, custom
      `fan_processing_catalysts/*` tag entries, flow motion, sounds or particles; `create:mechanical_crafting`,
      `create:filling`, `create:emptying`,
      `create:item_application`, `create:sequenced_assembly` and the like are not parsed),
      mechanical saw behaviour beyond upward-facing item cutting (no block/tree breaking in
      front of a horizontal saw, no saw damage to entities inside, no filter slot, no
      funnel/belt export—depot insertion and item entity drops replace it—no `woodcutting`
      compat recipes and no package cutting),
      deployer interactions beyond downward depot deploying and
      `create:item_application` USE on the block two blocks in front (`PUNCH`
      breaking/harvesting and other world block `USE` actions on world blocks
      and item entities, redstone locking, the filter slot, overflow collection, tool
      durability damage, and `axis_along_first=false` since that property is not in the
      vanilla `PROPERTIES` table and the default `true` mapping is used),
      Create's fluid ingredients and outputs of processing recipes (compacting and mixing
      recipes with fluid ingredients load with `has_fluid` but never match, fluid tanks of the
      basin are not stored or simulated), Create's remaining blaze burner details (creative
      blaze cake cycling, flint-and-steel lighting, the `regular_blaze_burner_fuels` data map,
      deployer feeding without overflow and the client's `blaze` block state, which stays the
      official default `blaze=none` so heat is server-side), square press compression recipes
      for crafting recipes the press would compress (4
      or 9 identical ingredients: the mixer ignores them like Create, the press does not craft
      them natively), and
      mod behaviour, and dynamic items have no mod components. The large water wheel's two-block
      `extension` structure is not specially handled (both halves get their own dynamic block
      entity) and water wheel flow is verified without flowing water in the automated tests
      (the flow-score helpers are unit-tested, real flowing-water wheels are not). Properties outside
      the vanilla `PROPERTIES` table are skipped (22 Create blocks whose properties are all
      outside it lose them), so the dynamic state space is a subset of the official registry.
      Vanilla clients (without the mods) cannot know dynamic block state ids or item ids; only a
      client with the matching mods (e.g. Create 6.0.10) and the client bridge decodes the
      official remapped ids into modded blocks/items, and dynamic states whose properties are
      not in the vanilla `PROPERTIES` table cannot be matched to their official state (they are
      only a subset of the official registry). The exported official menu ids are not wired to
      any internal dynamic menu yet; the 1.21.1 `update_recipes` payload remaps dynamic item
      ids, and Vanilla recipe serializers plus Create's standard processing recipe files
      (`create:milling`, `create:crushing`, `create:pressing`, `create:compacting`,
      `create:mixing`, `create:deploying`, `create:haunting`, `create:splashing`,
      `create:cutting`, `create:item_application`) are parsed
      natively, but only the
      millstone, the mechanical press (with depot and basin), the crushing wheels (with their
      controller), the mechanical mixer, the deployer (including item application on world
      blocks and depots), the mechanical saw and the encased fan
      have native block entity processing;
      the other
      Create processing recipes are skipped and not craftable on the native server yet. Light,
      collision and shape on the native server still use the generic placeholder (non-occluding,
      zero light dampening, full collision cube); clients with matching mods render the official
      models and shapes themselves.
      The registry/world bridge also exports data and lets Soulshale read/drive the official
      backend, without making the Rust world load Create behaviour; the official NeoForge
      server remains a separate process on its own port and world folder in the cache. With
      `SOULSHALE_FORWARD_TO` active the native Rust world is not reached on that port until
      forwarding is removed and the server restarted. Client-only setup (`--installClient`,
      rendering, shaders) is not covered by the automated tests.
  - **What the prototype host (default mode) does not do yet:** the FML launch probe uses a
    minimal stub `minecraft` module and a stub `neoforge` mod, not the real NeoForge server jar
    or a real Minecraft world; there is no real `net.minecraft` class layer in the sidecar host
    (blocks, items, registries, holders, block entities, menus, network, resources), so the real
    NeoForge universal jar and published mods such as Create 6.0.10 cannot construct their mod
    classes in host mode (real universal jar reaches `NeoForgeMod` construction and stops at
    `NoClassDefFoundError: net/minecraft/core/Holder`); no access transformers/coremods/Mixin on
    real Minecraft classes in host mode, no `NeoForge.EVENT_BUS` game bus, no
    registries/`DeferredRegister`, no server events/commands from mods beyond the `/neoforge
    post` probe. Use `official` mode for real published NeoForge mods until the Rust-side
    Minecraft layer or a tighter bridge exists.
  - **Create (NeoForge 1.21.1) assessment:** `create-1.21.1-6.0.10.jar` (Modrinth, 19,123,767
    bytes, SHA-256 `ef87fe5709f1ba1f5b8bb20a2925b5afb4669e178fd6d8bf10c167759eefe37a`) was inspected
    read-only without modifying it. It has 2,692 Create classes plus nested jars
    (`flywheel-neoforge-1.21.1-1.0.6`, `ponder-neoforge-1.0.82+mc1.21.1`,
    `Registrate-MC1.21-1.3.0+67`), `create.mixins.json`, and requires `neoforge [21.1.219,)`,
    `minecraft [1.21.1]`, `ponder` and (client) `flywheel`. It registers blocks, block entities,
    items, fluids, menus, entities, recipes, capabilities and client renderers through NeoForge
    registries/events and Mixin. Unmodified Create 6.0.10 now loads and boots in the **official
    runtime mode** described above (verified by tests/logs), but it does not yet run inside the
    stub sidecar host. On Soulshale's native server, unmodified Create 6.0.10 blocks/items from
    the bridge's registry snapshot are registered dynamically and, for a real Create client
    with the client bridge, remapped to the official registry ids so basic Create blocks and
    items can be placed, sent and rendered (cogwheel, shaft, fluid pipe, andesite alloy,
    creative motor/water wheels with kinetic/stress semantics are verified; see above), while
    Create's full behaviour (gearboxes, recipes, menus, GUIs and rendering of most other
    block entities) is not implemented natively; forwarding to the official NeoForge server
    remains the path for full unmodified Create gameplay.
- A future loader integration should add one module per loader behind a small internal interface
  (metadata scanner + dependency rules + Java host launcher + capability list) rather than
  branching inside the resolver. The resolver's version predicates and load-order logic are
  reusable; the metadata format, entry model and event bridge are not.
- Recommended order: keep the official NeoForge runtime as the working path for unmodified
  published NeoForge mods (Create 6.0.10 boots there, and the configuration-phase transfer
  gateway or raw `SOULSHALE_FORWARD_TO` forwarding lets players join it through Soulshale's
  port), then either bridge that server deeper into Soulshale (shared world/player state instead
  of raw TCP forwarding) or grow the Fabric `net.minecraft` subset and a shared named Minecraft
  layer so both loaders can run mods inside the Rust server. Forwarding still hands the
  connection to a separate official process; this is documented here rather than presented as
  native-world compatibility.

## 5. Other ecosystems

| Jar kind | Detection | Behaviour in this fork |
|---|---|---|
| Fabric (`fabric.mod.json`) | works | loaded through Fabric Loader when the bridge API is sufficient |
| `META-INF/neoforge.mods.toml` | works | loaded by the `plugins/neoforge/` plugin (`soulshale-neoforge-layer` + `soulshale-neoforge`): host mode resolves the descriptor and loads `@Mod` classes with the real NeoForge event bus; official mode (`SOULSHALE_NEOFORGE_MODE=official`) installs and launches the real NeoForge 21.1.268 server (patched Minecraft 1.21.1 + ModLauncher/FML from the SHA-256-pinned official installer) with the jars from `mods/`, verified with unmodified Create 6.0.10 (see section 4); without that plugin the Fabric layer refuses the jar in `mods/` and names mods, versions and required `neoforge`/`minecraft` ranges |
| `META-INF/mods.toml` | works | same descriptor parser, refused in `mods/` |
| Bukkit/Spigot/Paper (`plugin.yml`, `paper-plugin.yml`) | works | refused in `mods/`; belongs in `plugins/` where the Open Bukkit Layer loads it unchanged |
| Native/WASM Soulshale plugins | unchanged | `plugins/<id>/`, not affected by the mod layer |

The separation is deliberate: Paper jars and Fabric mods can both be installed at the same time
(Paper jars in `plugins/`, Fabric mods in `mods/`, each with its own mechanism), and native or
WASM plugins keep working through the existing plugin host.
