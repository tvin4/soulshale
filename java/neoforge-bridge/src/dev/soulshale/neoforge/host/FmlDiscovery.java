package dev.soulshale.neoforge.host;

import cpw.mods.modlauncher.api.IEnvironment;
import cpw.mods.modlauncher.api.ILaunchHandlerService;
import cpw.mods.modlauncher.api.IModuleLayerManager;
import cpw.mods.modlauncher.api.TypesafeMap;
import cpw.mods.modlauncher.serviceapi.ILaunchPluginService;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.ServiceLoader;
import java.util.Set;
import java.util.function.Function;
import java.util.stream.Stream;
import net.neoforged.fml.loading.ImmediateWindowHandler;
import net.neoforged.fml.loading.moddiscovery.ModDiscoverer;
import net.neoforged.fml.loading.moddiscovery.ModValidator;
import net.neoforged.fml.loading.moddiscovery.locators.ModsFolderLocator;
import net.neoforged.fml.loading.progress.StartupNotificationManager;
import net.neoforged.neoforgespi.ILaunchContext;
import net.neoforged.neoforgespi.language.IModInfo;
import net.neoforged.neoforgespi.locating.IModFile;

/**
 * Real FML 4.0.45 mod discovery ({@code ModDiscoverer}, {@code ModValidator} and
 * SecureJarHandler-backed mod files) without a full ModLauncher game launch. Runs the FML
 * discovery pipeline over the {@code mods/} folder and returns the discovered mod metadata and
 * non-fatal warnings. This validates descriptors, mod ids, language loaders and the file scanning
 * through the upstream FML code; the prototype host still instantiates the mod classes itself.
 */
final class FmlDiscovery {
  record Mod(String id, String version, String displayName) {}

  record Result(List<Mod> mods, List<String> warnings) {}

  private FmlDiscovery() {}

  static Result discover(Path modsDir) throws Exception {
    Path absMods = modsDir.toAbsolutePath().normalize();
    Path gameDir = absMods.getParent();
    TypesafeMap map = new TypesafeMap(IEnvironment.class);
    map.computeIfAbsent(IEnvironment.Keys.GAMEDIR.get(), key -> gameDir);
    map.computeIfAbsent(IEnvironment.Keys.VERSION.get(), key -> "1.21.1");
    IEnvironment environment = new IEnvironment() {
      @Override
      public <T> Optional<T> getProperty(TypesafeMap.Key<T> key) {
        return map.get(key);
      }

      @Override
      public <T> T computePropertyIfAbsent(
          TypesafeMap.Key<T> key, Function<? super TypesafeMap.Key<T>, ? extends T> value) {
        return map.computeIfAbsent(key, value);
      }

      @Override
      public Optional<ILaunchPluginService> findLaunchPlugin(String name) {
        return Optional.empty();
      }

      @Override
      public Optional<ILaunchHandlerService> findLaunchHandler(String name) {
        return Optional.empty();
      }

      @Override
      public Optional<IModuleLayerManager> findModuleLayerManager() {
        return Optional.empty();
      }
    };
    Set<Path> located = new HashSet<>();
    ILaunchContext context = new ILaunchContext() {
      @Override
      public IEnvironment environment() {
        return environment;
      }

      @Override
      public <T> Stream<ServiceLoader.Provider<T>> loadServices(Class<T> service) {
        return ServiceLoader.load(service, FmlDiscovery.class.getClassLoader()).stream();
      }

      @Override
      public List<String> modLists() {
        return List.of();
      }

      @Override
      public List<String> mods() {
        return List.of();
      }

      @Override
      public List<String> mavenRoots() {
        return List.of();
      }

      @Override
      public boolean isLocated(Path path) {
        return located.contains(path);
      }

      @Override
      public boolean addLocated(Path path) {
        return located.add(path);
      }
    };
    // ModDiscoverer reports progress through this meter; with no early window provider there is
    // no meter until one is installed (the same object FML installs during a normal launch).
    Field progress = ImmediateWindowHandler.class.getDeclaredField("earlyProgress");
    progress.setAccessible(true);
    progress.set(null, StartupNotificationManager.addProgressBar("Soulshale FML discovery", 1));

    ModsFolderLocator locator = new ModsFolderLocator(absMods, "soulshale");
    ModDiscoverer discoverer = new ModDiscoverer(context, List.of(locator));
    ModValidator validator = discoverer.discoverMods();
    validator.stage1Validation();

    Field issuesField = ModValidator.class.getDeclaredField("issues");
    issuesField.setAccessible(true);
    List<String> errors = new ArrayList<>();
    List<String> warnings = new ArrayList<>();
    for (Object issue : (List<?>) issuesField.get(validator)) {
      String text = String.valueOf(issue);
      if (text.startsWith("ERROR")) {
        errors.add(text);
      } else {
        warnings.add(text);
      }
    }
    if (!errors.isEmpty()) {
      throw new IllegalStateException(String.join("; ", errors));
    }

    Field modFilesField = ModValidator.class.getDeclaredField("modFiles");
    modFilesField.setAccessible(true);
    List<Mod> mods = new ArrayList<>();
    for (Object list : ((Map<?, ?>) modFilesField.get(validator)).values()) {
      for (Object raw : (List<?>) list) {
        IModFile file = (IModFile) raw;
        for (IModInfo info : file.getModInfos()) {
          mods.add(new Mod(
              info.getModId(), String.valueOf(info.getVersion()), info.getDisplayName()));
        }
      }
    }
    return new Result(List.copyOf(mods), List.copyOf(warnings));
  }
}
