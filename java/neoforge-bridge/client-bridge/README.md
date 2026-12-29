# Soulshale Client Bridge (NeoForge 21.1 client mod)

A tiny client-side companion mod for NeoForge 21.1.268 clients (including clients with
unmodified Create 6.0.10 loaded) that lets them connect to Soulshale's **native** server on
Soulshale's own port. NeoForge clients normally disconnect from a non-NeoForge server during
configuration (`You are trying to connect to a server that is not running NeoForge...`); this
mod cancels `NetworkRegistry.initializeOtherConnection`, marks the connection as `OTHER` with
an empty payload setup, loads the default server configs and installs NeoForge's packet
filters, so the client continues on the vanilla 1.21.1 protocol.

This bridge is generic: it contains no Create-specific code. It is provisional until the
native server emulates NeoForge's configuration negotiation itself. With a client that has the
same mods loaded as the server's bridge exports, Soulshale remaps its dynamic block states,
items and block entity types to the official NeoForge registry ids on the wire, so unmodified
modded clients decode chunks, block updates and inventories normally.

## Building

Sources only (no compiled jars or Minecraft/NeoForge libraries are committed). Compile
against the libraries of a NeoForge 21.1.268 client installation
(`libraries/**/*.jar`, including the NeoForge universal jar, the Minecraft client jar and
`com.mojang.datafixerupper`):

```text
javac -proc:none --release 21 -encoding UTF-8 -d classes -cp "<all client library jars joined by ;>" ^
    src/dev/soulshale/client/mixin/NetworkRegistryMixin.java ^
    src/dev/soulshale/client/SoulshaleClientMod.java
jar --create --file soulshale_client-1.0.0.jar -C classes . -C resources .
```

Put the jar into the client's `mods/` folder (or pass it as an extra client mod) and connect to
the native Soulshale server.

## Optional manual-test hooks

`SoulshaleClientMod` has no effect unless one of these settings is present (environment variable
or JVM property of the same name in lower case with dots):

- `SOULSHALE_CLIENT_BOOTSTRAP`: `;`-separated chat commands sent once after joining.
- `SOULSHALE_CLIENT_BOOTSTRAP_LATE`: same, sent 80 ticks after joining.
- `SOULSHALE_CLIENT_CLICK`: `x,y,z,face[,dx,dy,dz]` right click sent through
  `MultiPlayerGameMode.useItemOn` 50 ticks after joining.
- `SOULSHALE_CLIENT_CREATIVE`: `slot,itemId[,count]` sends `ServerboundSetCreativeModeSlot`
  45 ticks after joining.
- `SOULSHALE_CLIENT_DEBUG`: non-empty toggles the F3 debug screen 40 ticks after joining.
- `SOULSHALE_CLIENT_DUMP_SLOT`: inventory slot index whose stack (and any container
  component's non-empty items) is printed as `[soulshale_client] dump ...` 90 ticks after
  joining.
- `SOULSHALE_CLIENT_RECIPES`: comma-separated recipe ids; 90 ticks after joining, prints the
  client's recipe count and the result item of each recipe as `[soulshale_client] recipe ...`.
- `SOULSHALE_CLIENT_SCREENSHOT`: saves a screenshot (relative to the game directory) 100 ticks
  after joining.

## Verified

With NeoForge 21.1.268, unmodified Create 6.0.10 and this jar in the client's `mods/`, a real
client connected to the native Soulshale server on port 25576 and:

- the server placed `create:cogwheel[axis=x,waterlogged=false]` and `create:fluid_pipe`; the
  client decoded the official remapped state ids from chunks and block updates and rendered the
  Create models, lit by the surrounding light (targeted block in F3: `create:cogwheel`,
  `axis: x`, `waterlogged: false`; `create:fluid_pipe`);
- right-clicking a `create:cogwheel` with empty hand / Create items in hand left the block as
  `create:cogwheel` (previously the raw internal state id in the click's `block_update` was
  decoded by the official client as `create:encased_fluid_pipe`);
- `/give @s create:andesite_alloy` showed the Create item; sending a creative-mode
  `set_creative_mode_slot` with the client's official item id for `create:fluid_pipe` placed
  `create:fluid_pipe` in the world and it rendered correctly on the client;
- `/give @s minecraft:shulker_box[minecraft:container=[{slot:0b,item:{id:"create:andesite_alloy",count:1b}}]]`
  was decoded by the real client with the nested Create item intact (`client.log`:
  `[soulshale_client] dump slot 0: minecraft:shulker_box x1`,
  `[soulshale_client] dump container item: create:andesite_alloy x1`): item ids inside
  component values (containers, bundles, charged projectiles, pot decorations, food) are
  remapped on the wire at every nesting level;
- the native server loaded Create's Vanilla-format recipes from the mod jar (1006 recipes;
  `update_recipes` carries client item ids) and the real client's recipe manager contained
  2296 recipes (1290 Vanilla + 1006 Create) with `client.log`:
  `[soulshale_client] recipe create:crafting/kinetics/cogwheel: result create:cogwheel x1`,
  `.../gearshift: result create:gearshift x1` (uses the `c:dusts/redstone` tag from NeoForge's
  universal jar), `.../clutch: result create:clutch x1`, `.../fluid_pipe: result
  create:fluid_pipe x4`, `.../shaft: result create:shaft x8`, and an unknown id printing
  `missing`.

Earlier run on port 25575 (before the state remap): connected and stayed in the world:

```text
[Render thread/INFO] [net.minecraft.client.gui.screens.ConnectScreen/]: Connecting to 127.0.0.1, 25575
[Render thread/INFO] [net.minecraft.client.gui.components.ChatComponent/]: [System] [CHAT] CreateProbe joined the game
...
[Render thread/INFO] [net.minecraft.client.gui.components.ChatComponent/]: [System] [CHAT] CreateProbe drowned
```

The server log showed `CreateProbe ... logged in`, `logged in with entity id ... at (0.5, 63, 0.5)`.
Without this bridge the same client disconnects with the NeoForge "not running NeoForge" message.
