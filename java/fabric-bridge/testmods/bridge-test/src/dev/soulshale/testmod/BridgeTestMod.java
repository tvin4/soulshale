package dev.soulshale.testmod;

import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.Soulshale;
import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import net.fabricmc.api.ModInitializer;

/** A real Fabric mod that uses the Soulshale bridge API from its {@code main} entry point. */
public final class BridgeTestMod implements ModInitializer {
  @Override
  public void onInitialize() {
    Soulshale.registerCommand(
        "bridge-greet",
        "Greets from a Fabric mod",
        ctx -> {
          String who = ctx.getArgLine();
          if (who.isEmpty()) {
            who = "world";
          }
          return CommandResult.reply(
              "Hello from Fabric, " + who + "! (sender=" + ctx.getSenderName() + ")");
        });
    Soulshale.registerCommand(
        "bridge-broadcast",
        "Broadcasts a message through the host",
        ctx ->
            CommandResult.replyAndBroadcast(
                "Broadcast sent", "[Fabric] " + ctx.getArgLine()));
    Soulshale.registerCommand(
        "bridge-upcall",
        "Calls the host back from inside a command handler",
        ctx -> {
          Soulshale.broadcast("upcall from the Fabric mod to " + ctx.getSenderName());
          return CommandResult.reply("upcall done");
        });
    Soulshale.onPlayerJoin(
        (PlayerJoinEvent event) ->
            event.setJoinMessage(event.getPlayerName() + " joined the game (Fabric)"));
  }
}
