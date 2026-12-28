package dev.soulshale.neoforgertest;

import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;

/**
 * Test NeoForge mod built against the real FML {@code @Mod} annotation and the real NeoForge
 * event bus. Its {@code (IEventBus)} constructor is injected by the Soulshale prototype host and
 * registers a lambda listener on the mod event bus.
 */
@Mod("soulshale_neoforge_test")
public final class NeoForgeTestMod {
  public static volatile String constructorInfo = "none";
  public static volatile IEventBus modBus;

  public NeoForgeTestMod(IEventBus modEventBus) {
    constructorInfo = "injected";
    modBus = modEventBus;
    System.out.println("@@ FML_TEST_MOD_CONSTRUCTED id=soulshale_neoforge_test bus="
        + modEventBus.getClass().getName());
    modEventBus.addListener(
        (ProbeEvent event) -> {
          event.value = event.value + "+lambda";
        });
  }

  /** Fires a probe event on the FML-injected mod event bus and returns its value. */
  public static String fire(String value) {
    ProbeEvent event = new ProbeEvent(value);
    modBus.post(event);
    return event.value;
  }
}
