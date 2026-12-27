package net.minecraft.server;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.function.BooleanSupplier;
import net.minecraft.class_2926;
import net.minecraft.class_3218;
import net.minecraft.class_3949;
import net.minecraft.class_6860;

/**
 * Minimal intermediary {@code MinecraftServer} with the 1.21.1 method shapes Fabric API's
 * lifecycle {@code MinecraftServerMixin} injects into. The mod events are dispatched when these
 * methods run (or when the bridge calls the event invokers directly); the stub itself does not
 * run a Minecraft server.
 */
public class MinecraftServer {
  /** {@code MinecraftServer.ReloadableResources} ({@code MinecraftServer$class_6897}). */
  public static final class class_6897 {
    /** {@code ReloadableResources.resourceManager}. */
    public class_6860 comp_352() {
      return null;
    }
  }

  private class_6897 field_25318 = new class_6897();
  private final List<class_3218> worlds = new ArrayList<>();

  /** {@code MinecraftServer.runServer}. */
  public void method_29741() {
    this.method_3823();
    this.method_49385();
  }

  /** {@code MinecraftServer.setupServer}. */
  public boolean method_3823() {
    return true;
  }

  /** {@code MinecraftServer.createMetadata}. */
  public class_2926 method_49385() {
    return null;
  }

  /** {@code MinecraftServer.shutdown}. */
  public void method_3782() {
    Iterator<class_3218> iterator = worlds.iterator();
    while (iterator.hasNext()) {
      class_3218 world = iterator.next();
      world.close();
    }
  }

  /** {@code MinecraftServer.tick}. */
  public void method_3748(BooleanSupplier flag) {
    this.method_3813(flag);
  }

  /** {@code MinecraftServer.tickWorlds}. */
  public void method_3813(BooleanSupplier flag) {}

  /** {@code MinecraftServer.createWorlds}. */
  public void method_3786(class_3949 listener) {
    class_3218 world = new class_3218();
    Map<Object, Object> map = new LinkedHashMap<>();
    map.put(new Object(), world);
    worlds.add(world);
  }

  /** {@code MinecraftServer.reloadResources}. */
  public CompletableFuture<Void> method_29439(Collection<String> packs) {
    return CompletableFuture.completedFuture(null);
  }

  /** {@code MinecraftServer.save}. */
  public boolean method_3723(boolean silent, boolean flush, boolean force) {
    return true;
  }

  /** The resources handle passed to the data pack reload events. */
  public class_6897 resources() {
    return field_25318;
  }
}
