package dev.soulshale.neoforge.host;

import java.io.BufferedReader;
import java.io.File;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import net.neoforged.bus.api.BusBuilder;
import net.neoforged.bus.api.Event;
import net.neoforged.bus.api.IEventBus;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;

/**
 * Prototype NeoForge mod host: loads NeoForge mod jars with the real FML {@code @Mod} and
 * {@code @EventBusSubscriber} annotations, creates the real NeoForge {@link IEventBus}
 * ({@code net.neoforged:bus}) and injects it into mod constructors. The mod classes are scanned
 * from raw class files with ASM, so no ModLauncher and no transformed Minecraft classes are
 * needed for the prototype.
 *
 * <p>Protocol (stdout, lines starting with {@code @@}, logs go to stderr):
 * <ul>
 *   <li>startup: {@code @@ READY mods=<id>@<version>:<class>,...}
 *   <li>{@code post <eventClass> <arg>}: constructs the event with a {@code (String)} constructor,
 *       posts it on the mod event bus and answers {@code @@ POST <value>} (the {@code value()}
 *       method or {@code value} field of the event after listeners ran);
 *   <li>{@code shutdown}: answers {@code @@ BYE} and exits.
 * </ul>
 *
 * <p>Usage: {@code NeoForgeHost --mod <jar>|<modId>|<version> [--mod ...]}.
 */
public final class NeoForgeHost {
  private record ModSpec(String jar, String modId, String version) {}

  private record ModClass(String modId, String className) {}

  private record Subscriber(String modId, String bus, String className) {}

  private NeoForgeHost() {}

  public static void main(String[] args) throws Exception {
    Path modsDir = Paths.get("mods");
    List<String> hostArgs = new ArrayList<>();
    for (int i = 0; i < args.length; i++) {
      if (args[i].equals("--mods-dir")) {
        if (i + 1 >= args.length) {
          fail("--mods-dir needs a path");
        }
        modsDir = Paths.get(args[++i]);
      } else {
        hostArgs.add(args[i]);
      }
    }
    List<ModSpec> specs = parseSpecs(hostArgs.toArray(new String[0]));
    FmlDiscovery.Result fml;
    try {
      fml = FmlDiscovery.discover(modsDir);
    } catch (Throwable t) {
      fail("FML mod discovery failed: " + t.getMessage());
      return;
    }
    for (String warning : fml.warnings()) {
      System.err.println("[neoforge-host] FML warning: " + warning);
    }
    List<String> fmlIds = new ArrayList<>();
    for (FmlDiscovery.Mod mod : fml.mods()) {
      fmlIds.add(mod.id());
    }
    for (ModSpec spec : specs) {
      if (!fmlIds.contains(spec.modId())) {
        fail("FML did not discover mod " + spec.modId() + " in " + modsDir);
      }
    }
    List<String> fmlSummary = new ArrayList<>();
    for (FmlDiscovery.Mod mod : fml.mods()) {
      fmlSummary.add(mod.id() + " " + mod.version() + " (" + mod.displayName() + ")");
    }
    System.err.println("[neoforge-host] FML discovered " + fml.mods().size()
        + " mod(s): " + String.join(", ", fmlSummary));
    Map<String, Set<String>> jars = new LinkedHashMap<>();
    for (ModSpec spec : specs) {
      jars.computeIfAbsent(spec.jar(), k -> new LinkedHashSet<>());
    }
    Map<String, List<ModClass>> modClasses = new LinkedHashMap<>();
    Map<String, List<Subscriber>> subscribers = new LinkedHashMap<>();
    for (String jar : jars.keySet()) {
      scanJar(jar, modClasses, subscribers);
    }

    IEventBus bus = BusBuilder.builder().build();
    // Mod classes are not on the JVM class path themselves: load each mod jar in a child loader
    // whose parent is the host loader, so NeoForge's EventBus and annotations stay shared.
    List<URL> jarUrls = new ArrayList<>();
    for (String jar : jars.keySet()) {
      jarUrls.add(new File(jar).toURI().toURL());
    }
    URLClassLoader modLoader = new URLClassLoader(
        jarUrls.toArray(new URL[0]), NeoForgeHost.class.getClassLoader());
    List<String> loaded = new ArrayList<>();
    Set<String> loadedIds = new LinkedHashSet<>();
    for (ModSpec spec : specs) {
      String className = null;
      // A jar can declare several mods; each @Mod annotation carries the mod id.
      for (ModClass candidate : modClasses.getOrDefault(spec.jar(), List.of())) {
        if (candidate.modId().equals(spec.modId())) {
          className = candidate.className();
          break;
        }
      }
      if (className == null) {
        fail("mod " + spec.modId() + ": no class annotated with @Mod(\"" + spec.modId()
            + "\") in " + spec.jar());
      }
      Class<?> modClass = Class.forName(className, true, modLoader);
      Object instance = instantiate(modClass, bus);
      if (instance == null) {
        fail("mod " + spec.modId() + ": " + className
            + " has no () or (IEventBus) constructor");
      }
      loadedIds.add(spec.modId());
      loaded.add(spec.modId() + "@" + spec.version() + ":" + className);
      System.err.println("[neoforge-host] loaded " + spec.modId() + " " + spec.version()
          + " (" + className + ")");
    }

    for (Subscriber subscriber : subscribers.getOrDefault("*", List.of())) {
      registerSubscriber(bus, subscriber, loadedIds, modLoader);
    }

    System.out.println("@@ READY mods=" + String.join(",", loaded) + " fml=" + fml.mods().size());
    System.out.flush();

    BufferedReader in =
        new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    String line;
    while ((line = in.readLine()) != null) {
      line = line.trim();
      if (line.isEmpty()) {
        continue;
      }
      if (line.equals("shutdown")) {
        System.out.println("@@ BYE");
        System.out.flush();
        return;
      }
      if (line.startsWith("post ")) {
        String[] parts = line.split(" ", 3);
        String eventClass = parts[1];
        String arg = parts.length > 2 ? parts[2] : "";
        try {
          Class<?> type = Class.forName(eventClass, true, modLoader);
          Constructor<?> ctor = type.getConstructor(String.class);
          Event event = (Event) ctor.newInstance(arg);
          Object result = bus.post(event);
          System.out.println("@@ POST " + eventValue(result));
        } catch (Throwable t) {
          System.out.println("@@ ERROR " + t);
        }
        System.out.flush();
        continue;
      }
      System.out.println("@@ ERROR unknown command " + line);
      System.out.flush();
    }
  }

  private static void registerSubscriber(
      IEventBus bus, Subscriber subscriber, Set<String> modIds, ClassLoader modLoader) {
    String modId = subscriber.modId();
    if (!modId.isEmpty() && !modIds.contains(modId)) {
      return;
    }
    if (!subscriber.bus().isEmpty() && !subscriber.bus().equals("MOD")) {
      System.err.println(
          "[neoforge-host] skipping " + subscriber.className() + ": bus " + subscriber.bus()
              + " is not the mod event bus yet");
      return;
    }
    try {
      Class<?> type = Class.forName(subscriber.className(), true, modLoader);
      bus.register(type);
      System.err.println("[neoforge-host] subscribed " + subscriber.className());
    } catch (Throwable t) {
      System.err.println(
          "[neoforge-host] cannot subscribe " + subscriber.className() + ": " + t);
    }
  }

  private static Object instantiate(Class<?> type, IEventBus bus) throws Exception {
    // Prefer (IEventBus), the usual NeoForge mod constructor, then the no-argument constructor.
    for (Constructor<?> ctor : type.getDeclaredConstructors()) {
      Class<?>[] params = ctor.getParameterTypes();
      if (params.length == 1 && params[0] == IEventBus.class) {
        ctor.setAccessible(true);
        return ctor.newInstance(bus);
      }
    }
    for (Constructor<?> ctor : type.getDeclaredConstructors()) {
      if (ctor.getParameterCount() == 0) {
        ctor.setAccessible(true);
        return ctor.newInstance();
      }
    }
    return null;
  }

  private static void scanJar(
      String jar,
      Map<String, List<ModClass>> modClasses,
      Map<String, List<Subscriber>> subscribers)
      throws Exception {
    List<ModClass> mods = new ArrayList<>();
    List<Subscriber> subs = new ArrayList<>();
    try (ZipFile zip = new ZipFile(jar, StandardCharsets.UTF_8)) {
      var entries = zip.entries();
      while (entries.hasMoreElements()) {
        ZipEntry entry = entries.nextElement();
        String name = entry.getName();
        if (!name.endsWith(".class") || name.equals("module-info.class")
            || name.startsWith("META-INF/versions/")) {
          continue;
        }
        ClassNode node = new ClassNode();
        try (InputStream stream = zip.getInputStream(entry)) {
          new ClassReader(stream).accept(node, ClassReader.SKIP_CODE | ClassReader.SKIP_DEBUG
              | ClassReader.SKIP_FRAMES);
        }
        String className = node.name.replace('/', '.');
        AnnotationNode mod = find(node.visibleAnnotations, "Lnet/neoforged/fml/common/Mod;");
        if (mod != null) {
          String modId = stringValue(mod, "value");
          if (modId != null && !modId.isEmpty()) {
            mods.add(new ModClass(modId, className));
          }
        }
        AnnotationNode subscriber =
            find(node.visibleAnnotations, "Lnet/neoforged/fml/common/EventBusSubscriber;");
        if (subscriber != null) {
          String modId = stringValue(subscriber, "modid");
          String bus = enumValue(subscriber, "bus");
          subs.add(new Subscriber(modId == null ? "" : modId, bus == null ? "MOD" : bus,
              className));
        }
      }
    }
    modClasses.put(jar, mods);
    subscribers.computeIfAbsent("*", k -> new ArrayList<>()).addAll(subs);
  }

  private static AnnotationNode find(List<AnnotationNode> annotations, String descriptor) {
    if (annotations == null) {
      return null;
    }
    for (AnnotationNode annotation : annotations) {
      if (annotation.desc.equals(descriptor)) {
        return annotation;
      }
    }
    return null;
  }

  private static String stringValue(AnnotationNode annotation, String key) {
    if (annotation.values == null) {
      return null;
    }
    for (int i = 0; i + 1 < annotation.values.size(); i += 2) {
      if (key.equals(annotation.values.get(i)) && annotation.values.get(i + 1) instanceof String s) {
        return s;
      }
    }
    return null;
  }

  /** Reads an enum annotation member: ASM stores {@code {"L...;", "CONSTANT"}} or a String[]. */
  private static String enumValue(AnnotationNode annotation, String key) {
    if (annotation.values == null) {
      return null;
    }
    for (int i = 0; i + 1 < annotation.values.size(); i += 2) {
      if (!key.equals(annotation.values.get(i))) {
        continue;
      }
      Object value = annotation.values.get(i + 1);
      if (value instanceof String[] pair && pair.length == 2) {
        return pair[1];
      }
      if (value instanceof List<?> list && list.size() == 2 && list.get(1) instanceof String s) {
        return s;
      }
    }
    return null;
  }

  private static List<ModSpec> parseSpecs(String[] args) {
    List<ModSpec> specs = new ArrayList<>();
    for (int i = 0; i < args.length; i++) {
      if (!args[i].equals("--mod") || i + 1 >= args.length) {
        fail("usage: NeoForgeHost [--mods-dir <dir>] --mod <jar>|<modId>|<version>");
      }
      String[] parts = args[++i].split("\\|", 3);
      if (parts.length != 3) {
        fail("invalid --mod value: " + args[i]);
      }
      specs.add(new ModSpec(parts[0], parts[1], parts[2]));
    }
    if (specs.isEmpty()) {
      fail("no --mod entries given");
    }
    return specs;
  }

  private static String eventValue(Object event) {
    if (event == null) {
      return "null";
    }
    try {
      Method method = event.getClass().getMethod("value");
      Object value = method.invoke(event);
      return String.valueOf(value);
    } catch (ReflectiveOperationException ignored) {
      // Fall back to the field below.
    }
    try {
      Field field = event.getClass().getField("value");
      return String.valueOf(field.get(event));
    } catch (ReflectiveOperationException ignored) {
      return event.toString();
    }
  }

  private static void fail(String message) {
    System.out.println("@@ ERROR " + message);
    System.out.flush();
    System.err.println("[neoforge-host] " + message);
    System.exit(1);
  }
}
