package dev.soulshale.fabric.api;

import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import dev.soulshale.fabric.bridge.BridgeRuntime;
import java.util.function.Consumer;

/**
 * The server API of the Soulshale Fabric layer for Fabric mods (entry points
 * {@code ModInitializer} and {@code DedicatedServerModInitializer}).
 *
 * <pre>{@code
 * Soulshale.registerCommand("greet", "Says hello", ctx ->
 *     CommandResult.reply("Hello, " + ctx.getSenderName() + "!"));
 * Soulshale.onPlayerJoin(event -> event.setJoinMessage(event.getPlayerName() + " joined!"));
 * }</pre>
 */
public final class Soulshale {
  private Soulshale() {}

  /** Registers a server command (without slash); the last registration of a name wins. */
  public static void registerCommand(String name, String description, ModCommandHandler handler) {
    BridgeRuntime.registerCommand(name, description, handler);
  }

  /** Registers a handler for players joining. */
  public static void onPlayerJoin(Consumer<PlayerJoinEvent> handler) {
    BridgeRuntime.onPlayerJoin(handler);
  }

  /** Registers a handler for players leaving. */
  public static void onPlayerLeave(Consumer<PlayerJoinEvent> handler) {
    BridgeRuntime.onPlayerLeave(handler);
  }

  /** Sends a chat message to every player on the server. */
  public static void broadcast(String message) {
    BridgeRuntime.broadcast(message);
  }

  /** Sends a chat message to one player (by UUID string). */
  public static void sendToPlayer(String playerUuid, String message) {
    BridgeRuntime.sendToPlayer(playerUuid, message);
  }
}
