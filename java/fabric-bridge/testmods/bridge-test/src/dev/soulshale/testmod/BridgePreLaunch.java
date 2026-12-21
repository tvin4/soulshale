package dev.soulshale.testmod;

import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;
import net.fabricmc.loader.api.FabricLoader;

/** The {@code preLaunch} entry point, invoked by Fabric Loader while Knot starts. */
public final class BridgePreLaunch implements PreLaunchEntrypoint {
  @Override
  public void onPreLaunch() {
    System.out.println(
        "PRELAUNCH_OK soulshale-bridge-test on Fabric Loader "
            + FabricLoader.getInstance().getModContainer("fabricloader")
                .map(c -> c.getMetadata().getVersion().getFriendlyString())
                .orElse("unknown"));
  }
}
