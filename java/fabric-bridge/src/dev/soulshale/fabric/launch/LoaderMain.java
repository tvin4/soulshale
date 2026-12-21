package dev.soulshale.fabric.launch;

import net.fabricmc.api.EnvType;
import net.fabricmc.loader.impl.launch.knot.Knot;

/**
 * The JVM entry point of the Soulshale Fabric layer (on the application class path). It routes
 * all standard output and error through the protocol channel and hands over to the unmodified
 * Fabric Loader's Knot launcher with the {@link SoulshaleGameProvider}.
 */
public final class LoaderMain {
  private LoaderMain() {}

  public static void main(String[] args) {
    ProtocolOut.install();
    Knot.launch(args, EnvType.SERVER);
  }
}
