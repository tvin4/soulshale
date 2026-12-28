package dev.soulshale.neoforgertest;

import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;

/**
 * Test NeoForge mod built against the real FML {@code @Mod} annotation and the real NeoForge
 * event bus. Its {@code (IEventBus)} constructor is injected by the Soulshale prototype host and
 * registers a lambda listener on the mod event bus.
 */
@Mod("soulshale-neoforge-test")
public final class NeoForgeTestMod {
  public static volatile String constructorInfo = "none";

  public NeoForgeTestMod(IEventBus modEventBus) {
    constructorInfo = "injected";
    modEventBus.addListener(
        (ProbeEvent event) -> {
          event.value = event.value + "+lambda";
        });
  }
}
