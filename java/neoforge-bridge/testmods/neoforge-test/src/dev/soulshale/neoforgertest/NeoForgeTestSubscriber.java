package dev.soulshale.neoforgertest;

import net.neoforged.bus.api.SubscribeEvent;
import net.neoforged.fml.common.EventBusSubscriber;

/**
 * A class annotated with NeoForge's real {@code @EventBusSubscriber} annotation; its static
 * {@code @SubscribeEvent} method is discovered by the prototype host from the class file and
 * registered on the real NeoForge event bus.
 */
@EventBusSubscriber(modid = "soulshale-neoforge-test")
public final class NeoForgeTestSubscriber {
  @SubscribeEvent
  public static void onProbe(ProbeEvent event) {
    event.value = event.value + "+subscriber";
  }
}
