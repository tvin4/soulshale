package dev.soulshale.testmod;

import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import net.fabricmc.api.DedicatedServerModInitializer;

/** The {@code server} entry point of the bridge test mod. */
public final class BridgeServerMod implements DedicatedServerModInitializer {
  @Override
  public void onInitializeServer() {
    Soulshale.registerCommand(
        "bridge-server",
        "Registered from the server entry point",
        ctx -> CommandResult.reply("Server entrypoint of soulshale-bridge-test ran"));
    Soulshale.onPlayerLeave(
        (PlayerJoinEvent event) ->
            event.setJoinMessage(event.getPlayerName() + " left the game (Fabric)"));
  }
}
