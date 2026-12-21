package dev.soulshale.fabric.launch;

import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Collection;
import java.util.Collections;
import java.util.EnumSet;
import java.util.Set;
import net.fabricmc.loader.api.VersionParsingException;
import net.fabricmc.loader.api.metadata.ModDependency;
import net.fabricmc.loader.impl.game.GameProvider;
import net.fabricmc.loader.impl.game.patch.GameTransformer;
import net.fabricmc.loader.impl.launch.FabricLauncher;
import net.fabricmc.loader.impl.metadata.BuiltinModMetadata;
import net.fabricmc.loader.impl.metadata.ModDependencyImpl;
import net.fabricmc.loader.impl.util.Arguments;

/**
 * The Fabric Loader game provider of the Soulshale Fabric layer.
 *
 * <p>Fabric Loader was written for a JVM that runs Minecraft's own server classes. Soulshale keeps
 * the game in Rust, so this provider replaces the Minecraft game provider: it contributes the
 * built-in mods ({@code minecraft} with the game version, {@code java}) that mod dependencies are
 * resolved against, hands Fabric Loader the bridge classes as the game class path, and launches
 * the Soulshale bridge host instead of {@code net.minecraft.server.Main}. Fabric Loader itself
 * (mod discovery in {@code mods/}, {@code fabric.mod.json}, dependency resolution, nested jars,
 * Mixin, entry points, access wideners) is unmodified.
 */
public final class SoulshaleGameProvider implements GameProvider {
  private static final String HOST_CLASS = "dev.soulshale.fabric.host.FabricHost";

  private final Arguments arguments = new Arguments();
  private final GameTransformer transformer = new GameTransformer();

  private static String property(String name, String fallback) {
    String value = System.getProperty(name);
    return value == null || value.isEmpty() ? fallback : value;
  }

  @Override
  public String getGameId() {
    return "minecraft";
  }

  @Override
  public String getGameName() {
    return "Minecraft";
  }

  @Override
  public String getRawGameVersion() {
    return property("soulshale.minecraft.version", "1.21.1");
  }

  @Override
  public String getNormalizedGameVersion() {
    return getRawGameVersion();
  }

  @Override
  public Collection<BuiltinMod> getBuiltinMods() {
    BuiltinModMetadata.Builder meta;
    try {
      meta =
          new BuiltinModMetadata.Builder(getGameId(), getNormalizedGameVersion())
              .setName(getGameName());
      String java = property("soulshale.java.version", "21");
      meta.addDependency(
          new ModDependencyImpl(
              ModDependency.Kind.DEPENDS, "java", Collections.singletonList(">=" + java)));
    } catch (VersionParsingException e) {
      throw new RuntimeException("built-in mod metadata", e);
    }
    return Collections.singletonList(
        new BuiltinMod(Collections.singletonList(Paths.get(".")), meta.build()));
  }

  @Override
  public String getEntrypoint() {
    return HOST_CLASS;
  }

  @Override
  public Path getLaunchDirectory() {
    return Paths.get(".").toAbsolutePath().normalize();
  }

  @Override
  public boolean requiresUrlClassLoader() {
    return false;
  }

  @Override
  public Set<BuiltinTransform> getBuiltinTransforms(String className) {
    // Access wideners (`CLASS_TWEAKS`) apply to the bridge classes and to mods alike. The bridge
    // classes are environment-neutral, so nothing is stripped.
    return EnumSet.of(BuiltinTransform.CLASS_TWEAKS);
  }

  @Override
  public boolean isEnabled() {
    return System.getProperty("soulshale.fabric.host") != null;
  }

  @Override
  public boolean locateGame(FabricLauncher launcher, String[] args) {
    if (!isEnabled()) {
      return false;
    }
    arguments.parse(args);
    return true;
  }

  @Override
  public void initialize(FabricLauncher launcher) {
    transformer.locateEntrypoints(launcher, Collections.emptyList());
  }

  @Override
  public GameTransformer getEntrypointTransformer() {
    return transformer;
  }

  @Override
  public void unlockClassPath(FabricLauncher launcher) {
    // The bridge classes (host, protocol, mod API, the net.minecraft subset) live in their own
    // jar or classes directory that is NOT on the JVM's application class path: only then does
    // Knot's class loader load them, which is what lets mods mix into them.
    String bridge = System.getProperty("soulshale.fabric.bridgeDir");
    if (bridge == null || bridge.isEmpty()) {
      throw new IllegalStateException("soulshale.fabric.bridgeDir is not set");
    }
    launcher.addToClassPath(Paths.get(bridge));
  }

  @Override
  public void launch(ClassLoader loader) {
    try {
      Class<?> host = loader.loadClass(HOST_CLASS);
      host.getMethod("main", String[].class).invoke(null, (Object) arguments.toArray());
    } catch (ReflectiveOperationException e) {
      Throwable cause = e.getCause() == null ? e : e.getCause();
      throw new RuntimeException("cannot launch the Soulshale Fabric host", cause);
    }
  }

  @Override
  public Arguments getArguments() {
    return arguments;
  }

  @Override
  public String[] getLaunchArguments(boolean sanitize) {
    return arguments.toArray();
  }
}
