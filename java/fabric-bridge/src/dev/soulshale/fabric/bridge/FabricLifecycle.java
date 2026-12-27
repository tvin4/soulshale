package dev.soulshale.fabric.bridge;

import java.lang.reflect.Method;
import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.class_3218;
import net.minecraft.server.MinecraftServer;

/**
 * Fires the published Fabric API lifecycle events for the Soulshale host. The Fabric API module
 * {@code fabric-lifecycle-events-v1} is optional at compile time (it is only present when a mod
 * brings it), so the event holders and invokers are looked up reflectively. The server and world
 * instances are the intermediary-named {@code net.minecraft} objects declared by the bridge; mods
 * can attach listeners to the real Fabric API event objects and observe the host lifecycle and
 * ticks.
 */
public final class FabricLifecycle {
  private static final MinecraftServer SERVER = new MinecraftServer();
  private static final class_3218 OVERWORLD = new class_3218();

  private FabricLifecycle() {}

  /** Fires one lifecycle event by bridge method name; returns {@code {"available": bool}}. */
  public static Map<String, Object> fire(String name) {
    Map<String, Object> out = new LinkedHashMap<>();
    try {
      switch (name) {
        case "server_starting" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents",
                "SERVER_STARTING",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents$ServerStarting",
                "onServerStarting",
                new Class<?>[] {MinecraftServer.class},
                SERVER);
        case "server_started" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents",
                "SERVER_STARTED",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents$ServerStarted",
                "onServerStarted",
                new Class<?>[] {MinecraftServer.class},
                SERVER);
        case "server_stopping" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents",
                "SERVER_STOPPING",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents$ServerStopping",
                "onServerStopping",
                new Class<?>[] {MinecraftServer.class},
                SERVER);
        case "server_stopped" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents",
                "SERVER_STOPPED",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents$ServerStopped",
                "onServerStopped",
                new Class<?>[] {MinecraftServer.class},
                SERVER);
        case "server_tick_start" -> {
          fire(
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents",
              "START_SERVER_TICK",
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents$StartTick",
              "onStartTick",
              new Class<?>[] {MinecraftServer.class},
              SERVER);
          fire(
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents",
              "START_WORLD_TICK",
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents$StartWorldTick",
              "onStartTick",
              new Class<?>[] {class_3218.class},
              OVERWORLD);
        }
        case "server_tick_end" -> {
          fire(
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents",
              "END_SERVER_TICK",
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents$EndTick",
              "onEndTick",
              new Class<?>[] {MinecraftServer.class},
              SERVER);
          fire(
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents",
              "END_WORLD_TICK",
              "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents$EndWorldTick",
              "onEndTick",
              new Class<?>[] {class_3218.class},
              OVERWORLD);
        }
        case "world_load" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerWorldEvents",
                "LOAD",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerWorldEvents$Load",
                "onWorldLoad",
                new Class<?>[] {MinecraftServer.class, class_3218.class},
                SERVER,
                OVERWORLD);
        case "world_unload" ->
            fire(
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerWorldEvents",
                "UNLOAD",
                "net.fabricmc.fabric.api.event.lifecycle.v1.ServerWorldEvents$Unload",
                "onWorldUnload",
                new Class<?>[] {MinecraftServer.class, class_3218.class},
                SERVER,
                OVERWORLD);
        default -> throw new IllegalArgumentException("unknown lifecycle event " + name);
      }
    } catch (ClassNotFoundException e) {
      out.put("available", false);
      return out;
    } catch (ReflectiveOperationException e) {
      throw new IllegalStateException("Fabric API lifecycle event " + name + " failed: " + e, e);
    }
    out.put("available", true);
    return out;
  }

  /**
   * Runs the stub server through the methods Fabric API's lifecycle mixins inject into; every
   * event must be observed by mod listeners, which proves the mixins are applied.
   */
  public static Map<String, Object> selfTest() {
    Map<String, Object> out = new LinkedHashMap<>();
    try {
      Class.forName("net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents");
    } catch (ClassNotFoundException e) {
      out.put("available", false);
      return out;
    }
    SERVER.method_3786(null);
    SERVER.method_29741();
    SERVER.method_3748(() -> true);
    OVERWORLD.method_18765(() -> true);
    SERVER.method_3782();
    out.put("available", true);
    out.put("ran", true);
    return out;
  }

  private static void fire(
      String holderName,
      String fieldName,
      String invokerName,
      String methodName,
      Class<?>[] parameterTypes,
      Object... args)
      throws ReflectiveOperationException {
    Class<?> eventType = Class.forName("net.fabricmc.fabric.api.event.Event");
    Class<?> holder = Class.forName(holderName);
    Object event = holder.getField(fieldName).get(null);
    Object invoker = eventType.getMethod("invoker").invoke(event);
    Class<?> invokerType = Class.forName(invokerName);
    Method method = invokerType.getMethod(methodName, parameterTypes);
    method.invoke(invoker, args);
  }
}
