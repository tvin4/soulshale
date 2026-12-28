package dev.soulshale.fabric.bridge;

import dev.soulshale.fabric.launch.ProtocolOut;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicLong;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.api.metadata.ModMetadata;

/**
 * The line-delimited JSON bridge between the Rust host and the JVM side of the Fabric layer.
 *
 * <p>Both sides send requests ({@code {"id", "method", "params"}}) and notifications
 * ({@code {"method", "params"}}); a request is answered with {@code {"id", "ok", "result"}} or
 * {@code {"id", "ok": false, "error"}}. Requests from the host are handled on a worker thread so
 * the reader thread always stays free to receive the answers to calls the mods make to the host.
 */
public final class BridgeServer {
  /** Protocol revision of this bridge (documented in docs/ARCHITECTURE_JAVA_BRIDGE.md). */
  public static final int PROTOCOL = 1;

  private static final long CALL_TIMEOUT_SECONDS = 20;

  private final BufferedReader in =
      new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
  private final AtomicLong ids = new AtomicLong(1_000_000);
  private final Map<Long, CompletableFuture<Map<String, Object>>> pending = new ConcurrentHashMap<>();
  private final ExecutorService workers =
      Executors.newSingleThreadExecutor(
          r -> {
            Thread t = new Thread(r, "soulshale-fabric-bridge-worker");
            t.setDaemon(true);
            return t;
          });
  private volatile boolean running = true;
  private Thread reader;

  public BridgeServer() {
    BridgeRuntime.setServer(this);
  }

  /** Logs a line to the host (under its `stream`, "info", "warn" or "error"). */
  public static void log(String stream, String line) {
    Map<String, Object> params = new LinkedHashMap<>();
    params.put("stream", stream);
    params.put("line", line);
    ProtocolOut.emit(Json.stringify(notification("host.log", params)));
  }

  /** Starts the reader thread. */
  public synchronized void start() {
    if (reader != null) {
      throw new IllegalStateException("bridge already started");
    }
    reader = new Thread(this::readLoop, "soulshale-fabric-bridge-in");
    reader.setDaemon(true);
    reader.start();
  }

  /** Waits until the host closes the bridge (or sends `shutdown` and closes stdin). */
  public void await() throws InterruptedException {
    Thread t;
    synchronized (this) {
      t = reader;
    }
    if (t != null) {
      t.join();
    }
    workers.shutdown();
    try {
      workers.awaitTermination(5, TimeUnit.SECONDS);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
    }
  }

  /** Stops processing further requests from the host. */
  public void stop() {
    running = false;
    try {
      in.close();
    } catch (IOException e) {
      // Closing the pipe is best effort.
    }
  }

  /** Calls a method on the host and waits for its answer. */
  public Map<String, Object> call(String method, Map<String, Object> params) {
    long id = ids.incrementAndGet();
    CompletableFuture<Map<String, Object>> future = new CompletableFuture<>();
    pending.put(id, future);
    Map<String, Object> request = new LinkedHashMap<>();
    request.put("id", id);
    request.put("method", method);
    request.put("params", params == null ? new LinkedHashMap<>() : params);
    ProtocolOut.emit(Json.stringify(request));
    try {
      return future.get(CALL_TIMEOUT_SECONDS, TimeUnit.SECONDS);
    } catch (TimeoutException e) {
      pending.remove(id);
      throw new IllegalStateException("host call " + method + " timed out");
    } catch (InterruptedException e) {
      pending.remove(id);
      Thread.currentThread().interrupt();
      throw new IllegalStateException("host call " + method + " interrupted");
    } catch (ExecutionException e) {
      throw new IllegalStateException(
          "host call " + method + " failed: " + (e.getCause() == null ? e : e.getCause().getMessage()));
    }
  }

  /** Sends a notification to the host. */
  public void notify(String method, Map<String, Object> params) {
    ProtocolOut.emit(Json.stringify(notification(method, params)));
  }

  private static Map<String, Object> notification(String method, Map<String, Object> params) {
    Map<String, Object> message = new LinkedHashMap<>();
    message.put("method", method);
    message.put("params", params == null ? new LinkedHashMap<>() : params);
    return message;
  }

  private void readLoop() {
    try {
      while (running) {
        String line = in.readLine();
        if (line == null) {
          break;
        }
        String trimmed = line.trim();
        if (trimmed.isEmpty()) {
          continue;
        }
        Map<String, Object> message;
        try {
          message = Json.parseObject(trimmed);
        } catch (RuntimeException e) {
          log("error", "bridge: malformed line from host: " + e.getMessage());
          continue;
        }
        if (message.containsKey("id") && !message.containsKey("method")) {
          completeResponse(message);
        } else if (message.containsKey("method")) {
          Map<String, Object> params = Json.object(message.get("params"));
          if (message.containsKey("id")) {
            Object rawId = message.get("id");
            long id = rawId instanceof Number n ? n.longValue() : 0;
            workers.execute(() -> handleRequest(id, String.valueOf(message.get("method")), params));
          }
        }
      }
    } catch (IOException e) {
      if (running) {
        log("warn", "bridge: input closed: " + e.getMessage());
      }
    } finally {
      running = false;
      IllegalStateException closed = new IllegalStateException("bridge closed");
      for (Map.Entry<Long, CompletableFuture<Map<String, Object>>> e : pending.entrySet()) {
        e.getValue().completeExceptionally(closed);
      }
      pending.clear();
    }
  }

  private void completeResponse(Map<String, Object> message) {
    Object rawId = message.get("id");
    long id = rawId instanceof Number n ? n.longValue() : 0;
    CompletableFuture<Map<String, Object>> future = pending.remove(id);
    if (future == null) {
      return;
    }
    if (Json.bool(message.get("ok"), false)) {
      future.complete(Json.object(message.get("result")));
    } else {
      future.completeExceptionally(
          new IllegalStateException(String.valueOf(message.get("error"))));
    }
  }

  private void handleRequest(long id, String method, Map<String, Object> params) {
    Map<String, Object> response = new LinkedHashMap<>();
    response.put("id", id);
    try {
      Map<String, Object> result = dispatch(method, params);
      response.put("ok", true);
      response.put("result", result);
      if ("shutdown".equals(method)) {
        running = false;
      }
    } catch (RuntimeException e) {
      response.put("ok", false);
      response.put("error", String.valueOf(e.getMessage()));
    }
    ProtocolOut.emit(Json.stringify(response));
  }

  private Map<String, Object> dispatch(String method, Map<String, Object> params) {
    return switch (method) {
      case "ping" -> result("pong", true, "protocol", PROTOCOL);
      case "runtime.info", "mods.list" -> runtimeInfo();
      case "commands.list" -> result("commands", BridgeRuntime.commandList());
      case "commands.execute" -> executeCommand(params);
      case "events.player_join" -> BridgeRuntime.firePlayerEvent(
          "join",
          Json.string(params.get("name"), "Player"),
          Json.string(params.get("uuid"), ""));
      case "events.player_leave" -> BridgeRuntime.firePlayerEvent(
          "leave",
          Json.string(params.get("name"), "Player"),
          Json.string(params.get("uuid"), ""));
      case "events.server_starting" -> FabricLifecycle.fire("server_starting");
      case "events.server_started" -> FabricLifecycle.fire("server_started");
      case "events.server_stopping" -> FabricLifecycle.fire("server_stopping");
      case "events.server_stopped" -> FabricLifecycle.fire("server_stopped");
      case "events.server_tick_start" -> FabricLifecycle.fire("server_tick_start");
      case "events.server_tick_end" -> FabricLifecycle.fire("server_tick_end");
      case "events.world_load" -> FabricLifecycle.fire("world_load");
      case "events.world_unload" -> FabricLifecycle.fire("world_unload");
      case "events.lifecycle_selftest" -> FabricLifecycle.selfTest();
      case "networking.channels" -> FabricNetworking.channels();
      case "networking.receive" -> FabricNetworking.receive(
          Json.string(params.get("channel"), ""),
          Json.string(params.get("hex"), ""),
          Json.string(params.get("playerName"), ""),
          Json.string(params.get("playerUuid"), ""));
      case "shutdown" -> result("stopped", true);
      default -> throw new IllegalArgumentException("unknown bridge method " + method);
    };
  }

  private static Map<String, Object> executeCommand(Map<String, Object> params) {
    String name = Json.string(params.get("name"), "");
    List<String> args = new ArrayList<>();
    for (Object arg : Json.array(params.get("args"))) {
      args.add(String.valueOf(arg));
    }
    String senderName = Json.string(params.get("senderName"), "Server");
    String senderUuid = Json.string(params.get("senderUuid"), "");
    boolean player = Json.bool(params.get("player"), false);
    return BridgeRuntime.executeCommand(name, args, senderName, senderUuid, player);
  }

  private static Map<String, Object> runtimeInfo() {
    List<Object> mods = new ArrayList<>();
    for (ModContainer container : FabricLoader.getInstance().getAllMods()) {
      ModMetadata metadata = container.getMetadata();
      Map<String, Object> mod = new LinkedHashMap<>();
      mod.put("id", metadata.getId());
      mod.put("version", metadata.getVersion().getFriendlyString());
      mod.put("name", metadata.getName());
      mod.put("type", metadata.getType());
      mod.put("environment", BridgeRuntime.lower(metadata.getEnvironment().name()));
      mods.add(mod);
    }
    Map<String, Object> out = new LinkedHashMap<>();
    out.put("protocol", PROTOCOL);
    out.put("minecraft", FabricLoader.getInstance().getModContainer("minecraft")
        .map(c -> c.getMetadata().getVersion().getFriendlyString())
        .orElse("unknown"));
    out.put("fabricLoader", FabricLoader.getInstance().getModContainer("fabricloader")
        .map(c -> c.getMetadata().getVersion().getFriendlyString())
        .orElse("unknown"));
    out.put("mods", mods);
    out.put("commands", BridgeRuntime.commandList());
    return out;
  }

  private static Map<String, Object> result(Object... kv) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int i = 0; i + 1 < kv.length; i += 2) {
      map.put(String.valueOf(kv[i]), kv[i + 1]);
    }
    return map;
  }
}
