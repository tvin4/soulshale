package net.minecraft.server;

/**
 * Minimal Mojang-named game entry point for the bounded FML launch prototype. Real ModLauncher
 * invokes this {@code main} in the transformed {@code minecraft} module after FML's discovery
 * phase; it then drives FML's real mod initialization and verifies the constructed mod.
 */
public final class Main {
  private Main() {}

  public static void main(String[] args) throws Exception {
    System.out.println("@@ MINECRAFT_MAIN module=" + Main.class.getModule().getName()
        + " args=" + String.join(" ", args));
    try {
      Class<?> modLoader = Class.forName("net.neoforged.fml.ModLoader");
      java.util.concurrent.Executor direct = Runnable::run;
      Runnable tick = () -> {};
      modLoader
          .getMethod(
              "gatherAndInitializeMods",
              java.util.concurrent.Executor.class,
              java.util.concurrent.Executor.class,
              Runnable.class)
          .invoke(null, direct, direct, tick);
      boolean errors = (Boolean) modLoader.getMethod("hasErrors").invoke(null);
      System.out.println("@@ FML_GATHER_DONE errors=" + errors);
      if (errors) {
        throw new IllegalStateException("FML reported loading errors");
      }
      Class<?> modListClass = Class.forName("net.neoforged.fml.ModList");
      Object modList = modListClass.getMethod("get").invoke(null);
      Object container = modList.getClass()
          .getMethod("getModContainerById", String.class)
          .invoke(modList, "soulshale_neoforge_test");
      Class<?> modClass = null;
      Throwable firstError = null;
      for (ClassLoader loader : new ClassLoader[] {
          Main.class.getClassLoader(), Thread.currentThread().getContextClassLoader()}) {
        try {
          modClass = Class.forName("dev.soulshale.neoforgertest.NeoForgeTestMod", true, loader);
          break;
        } catch (Throwable t) {
          if (firstError == null) {
            firstError = t;
          }
        }
      }
      if (modClass == null) {
        try {
          java.lang.reflect.Field classesField =
              container.getClass().getDeclaredField("modClasses");
          classesField.setAccessible(true);
          java.util.List<?> classes = (java.util.List<?>) classesField.get(container);
          modClass = (Class<?>) classes.get(0);
        } catch (Throwable t) {
          firstError = t;
        }
      }
      if (modClass == null) {
        throw firstError != null ? firstError : new ClassNotFoundException("NeoForgeTestMod");
      }
      String fired =
          (String) modClass.getMethod("fire", String.class).invoke(null, "hello");
      System.out.println("@@ MAIN_MODLIST mod=" + modClass.getName()
          + " initialized=" + modClass.getField("constructorInfo").get(null)
          + " fired=" + fired);
    } catch (Throwable t) {
      System.out.println("@@ MAIN_ERROR " + t);
      t.printStackTrace(System.out);
    }
    System.out.flush();
  }
}
