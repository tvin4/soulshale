package dev.soulshale.fabric.host;

import dev.soulshale.fabric.bridge.BridgeRuntime;
import dev.soulshale.fabric.bridge.BridgeServer;
import dev.soulshale.fabric.bridge.FabricCommands;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.entrypoint.EntrypointContainer;

/**
 * The bridge host, loaded by Fabric's Knot class loader (so it and the mod API are in the
 * transformed class path and Mixins can target them). Fabric Loader has already resolved and
 * loaded the mods; the host invokes their {@code main} and {@code server} entry points, then
 * serves the bridge until the host closes it. {@code preLaunch} entry points are invoked by
 * Fabric Loader itself while Knot starts.
 */
public final class FabricHost {
  private FabricHost() {}

  public static void main(String[] args) throws Exception {
    invoke("main", ModInitializer.class, ModInitializer::onInitialize);
    invoke(
        "server",
        DedicatedServerModInitializer.class,
        DedicatedServerModInitializer::onInitializeServer);
    FabricCommands.registerAll();

    BridgeServer bridge = new BridgeServer();
    bridge.start();
    Map<String, Object> params = new LinkedHashMap<>();
    params.put("mods", modIds());
    bridge.notify("runtime.ready", params);
    bridge.await();
  }

  private static List<Object> modIds() {
    List<Object> ids = new ArrayList<>();
    for (var container : FabricLoader.getInstance().getAllMods()) {
      Map<String, Object> mod = new LinkedHashMap<>();
      mod.put("id", container.getMetadata().getId());
      mod.put("version", container.getMetadata().getVersion().getFriendlyString());
      mod.put("type", container.getMetadata().getType());
      ids.add(mod);
    }
    return ids;
  }

  private static <T> void invoke(String key, Class<T> type, Consumer<T> entrypoint) {
    for (EntrypointContainer<T> container :
        FabricLoader.getInstance().getEntrypointContainers(key, type)) {
      String modId = container.getProvider().getMetadata().getId();
      BridgeRuntime.setCurrentMod(modId);
      try {
        entrypoint.accept(container.getEntrypoint());
      } catch (Throwable t) {
        BridgeRuntime.setCurrentMod("unknown");
        System.err.println(
            "Fabric mod " + modId + " failed in its '" + key + "' entry point: " + t);
        t.printStackTrace();
        throw new RuntimeException("entry point '" + key + "' of mod " + modId + " failed", t);
      } finally {
        BridgeRuntime.setCurrentMod("unknown");
      }
    }
  }
}
