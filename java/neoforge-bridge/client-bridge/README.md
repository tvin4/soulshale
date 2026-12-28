# Soulshale Client Bridge (NeoForge 21.1 client mod)

A tiny client-side companion mod for NeoForge 21.1.268 clients (including clients with
unmodified Create 6.0.10 loaded) that lets them connect to Soulshale's **native** server on
Soulshale's own port. NeoForge clients normally disconnect from a non-NeoForge server during
configuration (`You are trying to connect to a server that is not running NeoForge...`); this
mod cancels `NetworkRegistry.initializeOtherConnection`, marks the connection as `OTHER` with
an empty payload setup, loads the default server configs and installs NeoForge's packet
filters, so the client continues on the vanilla 1.21.1 protocol.

This bridge is generic: it contains no Create-specific code. It is provisional until the
native server emulates NeoForge's configuration negotiation itself, and it does not yet make
dynamic block/item ids known to the client (that needs the official NeoForge registry id
remapping on the server side; vanilla ids in chunks already render normally).

## Building

Sources only (no compiled jars or Minecraft/NeoForge libraries are committed). Compile
against the libraries of a NeoForge 21.1.268 client installation
(`libraries/**/*.jar`, including the NeoForge universal jar and the Minecraft client jar):

```text
javac -proc:none --release 21 -encoding UTF-8 -d classes -cp "<all client library jars joined by ;>" \
    src/dev/soulshale/client/mixin/NetworkRegistryMixin.java
jar --create --file soulshale_client-1.0.0.jar -C classes . -C resources .
```

Put the jar into the client's `mods/` folder (or pass it as an extra client mod) and connect to
the native Soulshale server.

## Verified

With NeoForge 21.1.268, unmodified Create 6.0.10 and this jar in the client's `mods/`, a real
client connected to the native Soulshale server on port 25575 and remained in the world:

```text
[Render thread/INFO] [net.minecraft.client.gui.screens.ConnectScreen/]: Connecting to 127.0.0.1, 25575
[Render thread/INFO] [net.minecraft.client.gui.components.ChatComponent/]: [System] [CHAT] CreateProbe joined the game
...
[Render thread/INFO] [net.minecraft.client.gui.components.ChatComponent/]: [System] [CHAT] CreateProbe drowned
```

The server log showed `CreateProbe ... logged in`, `logged in with entity id ... at (0.5, 63, 0.5)`.
Without this bridge the same client disconnects with the NeoForge "not running NeoForge" message.
