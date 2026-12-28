package dev.soulshale.fabric.bridge;

import dev.soulshale.fabric.api.CommandContext;
import dev.soulshale.fabric.api.CommandResult;
import dev.soulshale.fabric.api.ModCommandHandler;
import dev.soulshale.fabric.api.event.PlayerJoinEvent;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;
import java.util.regex.Pattern;

/**
 * State of the Fabric mods that interacts with the Soulshale host: commands and player event
 * handlers registered through the mod API, attributed to the mod whose entry point is running.
 */
public final class BridgeRuntime {
  private static final Pattern COMMAND_NAME = Pattern.compile("[a-z0-9_.-]{1,64}");

  private record RegisteredCommand(String name, String description, String mod, ModCommandHandler handler) {}

  private static final Map<String, RegisteredCommand> COMMANDS = new LinkedHashMap<>();
  private static final List<Consumer<PlayerJoinEvent>> JOIN_HANDLERS = new CopyOnWriteArrayList<>();
  private static final List<Consumer<PlayerJoinEvent>> LEAVE_HANDLERS = new CopyOnWriteArrayList<>();
  private static final ThreadLocal<String> CURRENT_MOD = ThreadLocal.withInitial(() -> "unknown");

  private static volatile BridgeServer server;

  private BridgeRuntime() {}

  static void setServer(BridgeServer bridge) {
    server = bridge;
  }

  /** Sets the mod whose entry point or callback runs on this thread. */
  public static void setCurrentMod(String modId) {
    CURRENT_MOD.set(modId == null ? "unknown" : modId);
  }

  /** Registers a command for the mod that is currently being initialized. */
  public static void registerCommand(String name, String description, ModCommandHandler handler) {
    if (name == null || !COMMAND_NAME.matcher(name).matches()) {
      throw new IllegalArgumentException(
          "invalid command name '" + name + "' (lowercase letters, digits, '_', '-', '.'; 1-64)");
    }
    if (handler == null) {
      throw new IllegalArgumentException("command " + name + " has no handler");
    }
    String mod = CURRENT_MOD.get();
    synchronized (COMMANDS) {
      RegisteredCommand existing = COMMANDS.get(name);
      if (existing != null) {
        throw new IllegalStateException(
            "command /" + name + " is already registered by mod " + existing.mod());
      }
      COMMANDS.put(name, new RegisteredCommand(name, description == null ? "" : description, mod, handler));
    }
  }

  public static void onPlayerJoin(Consumer<PlayerJoinEvent> handler) {
    JOIN_HANDLERS.add(handler);
  }

  public static void onPlayerLeave(Consumer<PlayerJoinEvent> handler) {
    LEAVE_HANDLERS.add(handler);
  }

  /** Sends a chat message to every player through the host. */
  public static void broadcast(String message) {
    Map<String, Object> params = new LinkedHashMap<>();
    params.put("message", message);
    host().call("host.broadcast", params);
  }

  /** Sends a chat message to one player through the host. */
  public static void sendToPlayer(String playerUuid, String message) {
    Map<String, Object> params = new LinkedHashMap<>();
    params.put("uuid", playerUuid);
    params.put("message", message);
    host().call("host.send_player", params);
  }

  private static BridgeServer host() {
    BridgeServer current = server;
    if (current == null) {
      throw new IllegalStateException("the Soulshale bridge is not running");
    }
    return current;
  }

  /** Calls a host method from bridge-side networking hooks. */
  static Map<String, Object> hostCall(String method, Map<String, Object> params) {
    return host().call(method, params);
  }

  static List<Object> commandList() {
    List<Object> list = new ArrayList<>();
    synchronized (COMMANDS) {
      for (RegisteredCommand command : COMMANDS.values()) {
        Map<String, Object> entry = new LinkedHashMap<>();
        entry.put("name", command.name());
        entry.put("description", command.description());
        entry.put("mod", command.mod());
        list.add(entry);
      }
    }
    return list;
  }

  static Map<String, Object> executeCommand(
      String name, List<String> args, String senderName, String senderUuid, boolean player) {
    RegisteredCommand command;
    synchronized (COMMANDS) {
      command = COMMANDS.get(name);
    }
    Map<String, Object> out = new LinkedHashMap<>();
    if (command == null) {
      out.put("ok", false);
      out.put("message", "unknown Fabric mod command /" + name);
      return out;
    }
    setCurrentMod(command.mod());
    try {
      CommandResult result =
          command.handler().execute(new CommandContext(name, args, senderName, senderUuid, player));
      if (result == null) {
        result = CommandResult.reply("");
      }
      out.put("ok", result.isOk());
      out.put("message", result.getMessage());
      out.put("broadcast", result.getBroadcast());
    } catch (Throwable t) {
      out.put("ok", false);
      out.put("message", "command /" + name + " failed: " + t);
      out.put("error", t.toString());
    } finally {
      setCurrentMod("unknown");
    }
    return out;
  }

  static Map<String, Object> firePlayerEvent(String kind, String playerName, String playerUuid) {
    String defaultMessage =
        playerName + ("join".equals(kind) ? " joined the game" : " left the game");
    PlayerJoinEvent event = new PlayerJoinEvent(playerName, playerUuid, defaultMessage);
    List<Consumer<PlayerJoinEvent>> handlers = "join".equals(kind) ? JOIN_HANDLERS : LEAVE_HANDLERS;
    for (Consumer<PlayerJoinEvent> handler : handlers) {
      try {
        handler.accept(event);
      } catch (Throwable t) {
        BridgeServer.log("error", "player " + kind + " handler failed: " + t);
      }
    }
    Map<String, Object> out = new LinkedHashMap<>();
    out.put("cancelled", event.isCancelled());
    String message = event.getJoinMessage();
    out.put("message", defaultMessage.equals(message) ? null : message);
    out.put("defaultMessage", defaultMessage);
    return out;
  }

  /** Lower-case form of an environment name. */
  static String lower(Object value) {
    return String.valueOf(value).toLowerCase(Locale.ROOT);
  }
}
