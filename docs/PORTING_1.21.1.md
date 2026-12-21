# Porting Soulshale to Minecraft 1.21.1

This fork targets **Minecraft Java Edition 1.21.1** (protocol 767, data version 3955). This
document records the audit of the upstream project, what was built to make the port feasible,
the measured blockers, and the plan. It is deliberately explicit about what is **not** done:
the Rust game engine in this fork still runs Minecraft 26.4.1 on `main`/`develop`; the native
1.21.1 switch has **not** been completed and is not claimed.

## 1. Audit of the upstream project

- Upstream `hthoene/soulshale` is a Rust workspace of 30+ crates: `soulshale-server` (tick loop,
  worlds, slots), `soulshale-game` (gameplay simulation), `soulshale-gamedata`,
  `soulshale-worldgen`, `soulshale-protocol`, `soulshale-data` (generated tables), `soulshale-chunk`,
  `soulshale-light`, `soulshale-datapack`, `soulshale-datafix`, `soulshale-storage`,
  `soulshale-multiversion`, `soulshale-bedrock`, `soulshale-net`, `soulshale-plugin*` (native,
  WASM via an external layer, Open Bukkit Layer for Paper/Spigot jars).
- Vanilla data is never committed. `data/vanilla/version.toml` pins the version; build scripts of
  `soulshale-data` and `soulshale-multiversion` download the pinned server jar, run Mojang's data
  generator and `tools/extractor` (Java, compiled against the jar), normalise the JSON into a
  cache and generate Rust tables into `OUT_DIR`.
- `cargo xtask version update <id>` automates a **forward** switch: extract old and new jars,
  normalise, codegen, record packet vectors and goldens, run tests, write a change report.
- **Git history:** the project's first commits (2026-11-24) already target Minecraft 26.3; the
  pins moved 26.3 → 26.4-rc-1 → 26.4 → 26.4.1 (2026-12-18). `git log --follow data/vanilla/version.toml`
  and `git log --all --grep=1.21` show no commit where the native version was 1.21.1. There is no
  earlier native 1.21.1 implementation to restore. The only 1.21.1 assets upstream has are for
  the **multi-version client layer** (`data/multiversion/1.21.1/version.toml` plus generated
  translation tables): those describe 1.21.1 packet ids, registries and block states as a
  *client* connecting to a newer server, not the game simulation.
- Consequence: a native 1.21.1 port is a multi-version **back-port** across roughly ten Minecraft
  releases (1.21.2 … 1.21.11, 26.1 … 26.4.1), not a version bump.

## 2. What the automated switch to 1.21.1 reports

All numbers below come from `cargo xtask version update 1.21.1 --no-test` run in this fork on the
upstream code and from `cargo check --workspace` in the generated worktree
(`target/version/1.21.1/tree`). The report itself is 2,607 lines
(`target/version/1.21.1/change-report.md`).

### Pipeline steps

| Step | Result | Notes |
|---|---|---|
| extract pinned 26.4.1 and 1.21.1, normalise, codegen | **ok** | only after the extractor/normaliser fixes in section 3 |
| eggs and Minecraft versions | ok | |
| built-in block tags | **ok** (after the fix below) | tags that 1.21.1 does not define (e.g. `minecraft:bars`) keep their list and are reported instead of failing the step |
| plugin SDK names | ok | `crates/soulshale-keys/names.txt` regenerated |
| version strings | ok | README, workflows, deploy files rewritten in the worktree |
| packet test vectors | **failed** | `soulshale-protocol` does not compile against 1.21.1 data (166 errors) |
| benchmark Paper pin | ok | Paper 1.21.1 build 133 pinned |
| record goldens | **failed** | the Java golden harness does not compile against 1.21.1 (`javac: no source files` after filtering) |

### Data and protocol differences

- Protocol **779 → 767**; 10 packet types added, 46 removed, **37 packet entries with changed
  fields** (e.g. `add_entity` gained `xa/ya/za` and lost `movement`, `explode` was reshaped,
  `login` changed, command tree packets changed).
- Registrar differences: e.g. `minecraft:block` 1 added (`chain`) and **252 removed** (all
  1.21.2+ blocks such as pale oak / poplar families, etc.); item components, attributes,
  game rules, menu types, recipe serializers, particle types, data-driven registries
  (`block_sound_set`, cat/chicken/cow/wolf variants, ...) all differ.
- Data pack (built-in): hundreds of changed/removed advancements, recipes, tags, structures,
  worldgen definitions and 1,332 changed items (1.21.1 has no 26.x components such as
  `break_sound`, `item_model`, `tooltip_display`, `use_effects`, ...).
- Storage: data version 5141 → 3955; world upgrades of existing files would need the fixers in
  the other direction (this server targets 1.21.1, so 1.21.1 worlds must load as the *native*
  format and the repository's 26.x-oriented datafix tables must be revisited).
- **29 affected code areas** are listed in the report (protocol, chunk, block, datapack, game
  items/entities/fluids/menus, worldgen biomes/structures, command, storage, bedrock tables,
  proxy/loadbot protocol numbers, ...).

### Compile check against the 1.21.1 data (worktree)

`cargo check --workspace` stopped at the first failing dependencies:

| Crate | Result |
|---|---|
| `soulshale-data` (generated tables for 1.21.1) | compiles (1 warning) |
| `soulshale-protocol` | **166 errors** (renamed registries such as `command_argument_type` vs `command_suggestion_type`, changed packet structs, ...) |
| `soulshale-chunk` | 2 errors (`chunk_status` names `NOISE_BIOMES`, `TERRAIN` no longer exist) |
| `soulshale-block` | 11 errors |
| `soulshale-worldgen` | build script fails (1.21.1 worldgen data vs generated kernels/tables) |
| `soulshale-multiversion` | build script fails (the kept-versions list now contains 1.21.1 as current; steps for 1.21.x→1.21.1 are missing) |
| downstream crates (`soulshale-datapack`, `gamedata`, `game`, `storage`, `server`, ...) | not reached in this check; expect further errors |

Upstream commits that ported the code from 26.3 to 26.4 (early December 2026: protocol, worldgen
density functions, material rules, block/entity data, commands, ...) show the kind of work each
release step needed; doing that in reverse across ten releases is the bulk of the remaining
effort.

## 3. What was implemented for 1.21.1 in this fork

Branch `port/minecraft-1.21.1` and the commits already on `develop`:

1. **Windows/CI tooling fixes** (`xtask` did not build on Windows at all: Unix-only `std::os::unix`
   imports, `nice`/process groups, symlinks; `cargo metadata` path prefix handling in
   `affected`/`crate-map`).
2. **Extractor runs against 1.21.1** (`tools/extractor`, `crates/soulshale-datagen/src/vanilla.rs`):
   obfuscated pre-26.1 jars are now remapped to Mojang names for the *full* extractor too (it was
   only done for the multiversion extractor). Five extractor sources were made version-adaptive
   with reflection adapters:
   - `Blocks.java`: `isSolidRender`, `propagatesSkylightDown`, `getOcclusionShape`, `getOffset`
     (no-arg vs `(BlockGetter, BlockPos)`), `getLightDampening`/`getLightBlock`,
     `VoxelShape.move` double overloads, `VanillaRegistries.createWorldLookup` fallback;
   - `Fluids.java`: `isFalling()` vs the `falling` property, `getValues()` map vs stream;
   - `Registries.java`: `ResourceKey.identifier()` vs `location()`;
   - `Entities.java`: `EntityTypes` class (26.x) vs `EntityType` constants (1.21.1);
   - `DataFixTables.java`: `CompoundTag.keySet()` vs `getAllKeys()`, `StringTag` record
     accessors vs `getAsString()`.
   The extractor output for 26.4.1 was verified byte-identical to the pre-change output (except
   for a set-order difference in `datafix.json`, which the normaliser sorts).
3. **1.21.1 item components**: the 1.21.1 data generator has no
   `reports/minecraft/components/item/*.json`. `Items.java` now encodes each item's default
   components with the game's own `DataComponentMap.CODEC` using registry-aware `JsonOps`
   (1.21.1) and the normaliser falls back to the extractor's components when the report file is
   absent. Result: all 1,333 items of 1.21.1 have components (e.g. `wooden_sword` has the 1.21.1
   tool rules, without the 26.x `sword_instantly_mines` / creative fields).
4. **Worktree junctions on Windows** for `cargo xtask version update` (directory junction instead
   of an elevated symlink) so the preview pipeline runs on Windows.
5. **`place-tags` for older data packs**: block tags named by the 26.x tag source but absent from
   the 1.21.1 data pack (e.g. `minecraft:bars`) keep their list and are reported instead of
   failing the step; with this the preview reaches "built-in block tags: ok" and only the two
   steps in section 2 (packet test vectors, golden harness) still fail.
6. **Full change report and compile map** for 1.21.1 as summarised in section 2.

With these changes, `cargo xtask version update 1.21.1 --no-test` extracts 1.21.1, normalises
and generates the 1.21.1 data tables, regenerates plugin SDK names, keeps absent block tags,
records the Paper pin and writes the report; only package test vectors and golden recording
still fail (both because Rust/Java code does not compile against 1.21.1 yet).

## 4. What already supports 1.21.1

- `data/multiversion/1.21.1/version.toml` and its extracted data (packet ids, packet field
  shapes, registries, block states, entity metadata, tags) — usable as cross-checks for the
  native tables.
- The data pipeline itself (jar download + SHA-1 pin, datagen, extractor, normalisation,
  codegen), now working for 1.21.1.
- The Java bridge's Fabric runtime is pinned to **Fabric Loader 0.20.1 / Minecraft 1.21.1**
  independently of the engine port, so the mod layer already speaks 1.21.1 to mods.
- All extension systems (native plugins, WASM layer, Open Bukkit Layer) are untouched.

## 5. Plan to finish the native port

Ordered by dependency, each step ending in a buildable/tested state:

1. **Pipeline tail**: make `place_tags` tolerate tags absent from 1.21.1 (or source them from the
   1.21.1 data), port the Java golden harness to compile against 1.21.1, regenerate packet
   vectors. (Data already generates.)
2. **Protocol and registries**: adapt `soulshale-protocol` to the 1.21.1 packet set (166 errors
   listed), including command tree packet shape, `add_entity`, `explode`, `login` and the
   removed/added packets; regenerate protocol ids from the 1.21.1 data.
3. **Chunk, block and light layers**: fix `chunk_status` names and the block state/behaviour
   tables (252 removed blocks, 1 added; 1,332 changed item component sets).
4. **World generation**: port density functions, material rules, carvers and features back to
   1.21.1 (the 26.4 forward port touched many of these files); regenerate and compare goldens.
5. **Game data**: data pack loading (recipes, loot tables, advancements, tags, worldgen
   settings), dynamic registries, command tree, item components.
6. **Gameplay**: items, entities/attributes, fluids, menus, blocks, mobs — the largest manual
   area; parity scenarios against a Vanilla 1.21.1 server (`cargo xtask parity ...`).
7. **Storage and datafix**: native 1.21.1 world loading/saving, data version 3955; keep 26.x
   worlds upgradable or document the supported direction.
8. **Multi-version and Bedrock**: keep older/newer clients working if required (the upstream
   chain targets the current version; for 1.21.1 the kept-version data must be adjusted) and
   regenerate Bedrock tables for 1.21.1.
9. **Open Bukkit Layer pin**: upstream pins a layer built for 26.4.1; a 1.21.1 pin (or building
   the layer against 1.21.1) is required; the layer's README states NMS-reaching plugins need
   the newest release, Bukkit-API-only plugins work on older versions.
10. **Vanilla verification**: connect a real 1.21.1 client, parity tests, world round trips,
    performance comparison against upstream.

Until step 10 passes, releases of this fork must not claim a working native 1.21.1 engine. The
GitHub release notes and README status table state the engine version truthfully.

## 7. Progress log on `port/minecraft-1.21.1`

This branch now **pins `data/vanilla/version.toml` to 1.21.1** (protocol 767, data version
3955, server jar SHA-1 `59353fb4…`). The workspace is mid-port: `cargo check -p <crate>` per
crate shows the state below; the whole-workspace build (and therefore Fork CI on this branch)
stays red until the remaining crates are ported. Nothing of this is merged into `develop`/`main`.

| Step | State on the port branch | Evidence |
|---|---|---|
| `data/vanilla/version.toml` switched to 1.21.1 | done | build scripts extract/use the cached 1.21.1 data |
| `soulshale-data`, `soulshale-datapack` | compile with 1.21.1 data | `cargo check` |
| `soulshale-block` | compiles; unit tests pass (4/4) | 229 blocks that only exist after 1.21.1 removed from `class/blocks.rs`; `INHERITING_KINDS` regenerated for the 1.21.1 block classes (119 kinds); fluid tags absent from 1.21.1 (`bubble_column_can_occupy`, `supports_frogspawn`, `supports_lily_pad`, `supports_sugar_cane_adjacently`) replaced by the 1.21.1 Vanilla rules checked against the 1.21.1 jar bytecode (water source; water and `IceBlock`; water and `FROSTED_ICE`), 26.x-only code paths (potent sulfur state, pale moss carpet/hanging moss, `tip` property) removed/gated |
| `soulshale-chunk` | compiles; unit tests pass (20/20) | `ChunkStatus` is the 1.21.1 set of 12 statuses (`empty … biomes, noise, surface, carvers, features, initialize_light, light, spawn, full`), names `biomes`/`noise`/`surface`/`carvers`, `ChunkPyramid` requirements (structure_starts 8, biomes 1, carvers 1, initialize_light 1) and the resulting `reach()` distances; `pyramid_matches_vanilla` asserts the 1.21.1 pyramid |
| `soulshale-worldgen` build script | runs on 1.21.1 data | `NormalNoise::from_json` accepts 1.21.1 `firstOctave`/`amplitudes`; the noise router of 1.21.1 (inline aquifer and vein functions, `initial_density_without_jaggedness`) is compiled; settings whose density functions are not yet supported (`shifted_noise`, `cache_2d`, …) get a cargo warning and fall back to the interpreter. The runtime density-function/settings codecs still expect 26.x JSON names (e.g. `argument1`/`y_clamped_gradient`, `surface_rule`/`aquifers_enabled`) and must be adapted before 1.21.1 generation can run; this is the next worldgen task | 1.21.1 data pack directories hold only `density_function`, `noise`, `noise_settings` (configured features/carvers/templates come from the jar and the extracted data) |
| `soulshale-worldgen` library and unit tests | **compiles (0 errors, 0 warnings); 65 of 68 unit tests pass** | datagen generates the aliased registry name modules and `names::loot_table`; feature/carver/biome code adapted to 1.21.1 JSON (carvers in `minecraft:worldgen/configured_carver`, biome `carvers` object `{"air": ...}` and strings, carver config wrapper `config`, canyon top-level `yScale`, `CustomData.STREAM_CODEC` for the entity-data components, 1.21.1 data component stream codecs: 57 types, `brigadier`-free component validation, `S::Stack` for full item stacks in `charged_projectiles`/`bundle_contents`/`container`/food, 1.21.1 `BlockPredicate` and `FoodProperties`, trim material/pattern shapes, `is_transient` = `creative_slot_lock` + `map_post_processing`; entity data serializers reduced to the 1.21.1 set of 31, including `optional_uuid` and `compound_tag`; block survival rules for 1.21.1 `BushBlock` (dirt tag or farmland), dead bush, snow layer and sugar cane tags; `soulshale-block` tests still pass 4/4). Remaining 3 test failures: `carver::tests::loads_vanilla_carvers` (1.21.1 `CaveCarverConfiguration` has no `count`/`thickness`/`weird_thickness_bias` — the 1.21.1 cave carver config/carve algorithm still has to be ported), `feature::kinds::tree::tests::tree_like_features_place_on_flat_ground` (1.21.1 configured tree features use different field names, e.g. `trunk_provider` is missing in `minecraft:acacia`) and `feature::kinds::template::tests::every_template_feature_parses_and_places` (runtime density parser does not yet read 1.21.1 JSON: `shifted_noise`, `cache_2d`, `flat_cache`, `interpolated`, `y_clamped_gradient`, `argument1`/`argument2`, `weird_scaled_sampler`) |
| `soulshale-storage`, `soulshale-world` | **compile** | 12-status `ChunkStatus` thresholds and saved chunk status names adapted (`Noise` replaces `Terrain`); `world_fix`'s two 26.x-only registry names replaced by local constants; chunk status reading accepts the 1.21.1 status strings directly; chunk grouping groups `Noise` (the fused terrain pass). `soulshale-plugin-bridge` sources adapted the same way but the crate cannot compile until `soulshale-protocol` does |
| `soulshale-protocol` | **library compiles (166 → 0 errors)**; tests/benches not ported yet | command tree 1.21.1 wire form (see previous log); data components cut to the 57 types of 1.21.1 (removed 28 26.x-only components, `consume_effect_type` and fully-26.x predicate types, variant components/registries; adapted `unbreakable`, `lore`, `attribute_modifiers`, `enchantments`, `dyed_color`, `map_color`, `food`, `tool`, `trim`, `entity_data`/`block_entity_data` as `CustomData`, `bees`, `pot_item` decorations, full `ItemStack` wire form); entity data serializers reduced to the 1.21.1 set; packet set pruned and renamed to 1.21.1 (login `hello`/`key`/`game_profile`/`login_compression` without X25519 options handshake, configuration without dialogs/code-of-conduct/commands, play without test/debug/dialog/waypoint/split-recipe-book packets; `mount_screen_open`→`horse_screen_open`, `set_held_slot`→`set_carried_item`, `swing_animation`→`animate` (existing `Animate`), `punch`→`swing`, `pick_item_from_block`/`entity`→`pick_item`, `debug_subscription_request`→`debug_sample_subscription`, serverbound `change_game_mode`/`set_game_rule`/`spectator_action` removed; `set_time` is the 1.21.1 two-long form). The test client login was adapted to the 1.21.1 packet order but sends placeholder RSA key bytes (no RSA implementation in the protocol crate yet). Known remaining structural gaps: serverbound `interact` still uses the 26.x split layout instead of the 1.21.1 action enum, some component NBT schemas (`components_nbt`) are simplified/approximate, and `soulshale-command`/`item`/`gamedata`/`game`/`server`/`plugin-bridge` must be updated to the changed packet/component API |
| `soulshale-game`, `soulshale-server`, `soulshale-storage`, `soulshale-multiversion`, … | not yet reached | depend on the crates above; the multi-version kept list must drop versions newer than 1.21.1 and keep only older clients (1.20.1–1.20.6) |

**Update after the worldgen runtime port (2026-12-22):** the runtime density parser/settings now
read 1.21.1 JSON (`argument`/`argument1`/`argument2`, `shifted_noise`, `y_clamped_gradient`,
`interpolated` with `4 * size_horizontal`/`4 * size_vertical` cells, `cache`/`cache_once`/
`cache_2d`/`flat_cache`, `end_islands`, `weird_scaled_sampler` with the 1.21.1 `type_1`/`type_2`
rarity mappers, `surface_rule`, `aquifers_enabled` + inline aquifer router functions,
`initial_density_without_jaggedness` preliminary surface at threshold `0.390625`, 1.21.1
`spawn_target` climate points with quantized offset). Worldgen features/carvers were aligned with
1.21.1: configured features unwrap `config`; `CaveWorldCarver`/`NetherWorldCarver` 1.21.1
algorithms (hardcoded cave bounds, `yScale` config field, nether thickness/Y scale); 1.21.1 tree
`dirt_provider`/`force_dirt` (`TrunkPlacer.setDirtAt`), lake feature without 26.x predicates,
rule-based block state provider without `type`, state provider names, and new 1.21.1 feature
types (`random_patch`/`flower`/`no_bonemeal_flower`, `nether_forest_vegetation`,
`twisting_vines`, `weeping_vines`, `kelp`, `seagrass`, `sea_pickle`, `glowstone_blob`,
`basalt_columns`, `basalt_pillar`, `desert_well`, `ice_spike`, `coral_tree`/`coral_claw`/
`coral_mushroom`, `pointed_dripstone`/`dripstone_cluster`/`large_dripstone` 1.21.1 configs,
`forest_rock` via `block_blob`). Placement modifiers `carving_mask` (air mask stored on
`ProtoChunk`; liquid mask is empty as in 1.21.1, where only the air step runs) and
`random_offset` were added. `soulshale-worldgen` unit tests: **68/68 pass**; `soulshale-block`
4/4 and `soulshale-chunk` 20/20 still pass; `cargo check --lib` for the eight library crates
still exits 0. Integration tests, goldens and the remaining protocol-dependent crates are still
to be ported.

Order of work from here: (1) finish `soulshale-worldgen` registry renames and split the terrain
step per status; (2) adapt `soulshale-world`, `soulshale-storage`, `soulshale-plugin-bridge` to the
12 statuses; (3) port `soulshale-protocol`/`soulshale-command`/`soulshale-item` registries and
packets; (4) continue down the dependency graph (`soulshale-gamedata`, `soulshale-game`,
`soulshale-storage`, `soulshale-multiversion`, `soulshale-server`, `soulshale`); (5) regenerate
vectors and goldens and run the Vanilla parity harness against a 1.21.1 server.

## 8. Reproducing the current results

```sh
cargo xtask version update 1.21.1 --no-test     # writes target/version/1.21.1/change-report.md
cd target/version/1.21.1/tree && cargo check --workspace
```

Prerequisites: JDK 21+ (1.21.1 datagen), JDK 25 (26.4.1 datagen), network on the first run,
`SOULSHALE_CACHE_DIR` for the data cache if the default location is not wanted.
