package net.neoforged.neoforge.internal;

import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;

/**
 * Minimal stand-in for the built-in {@code neoforge} mod: satisfies the {@code neoforge}
 * dependency of real mods without loading NeoForge's Minecraft-touching classes yet.
 */
@Mod("neoforge")
public final class ProbeNeoForgeMod {
  public ProbeNeoForgeMod(IEventBus bus) {
    System.out.println("@@ NEOFORGE_STUB_CONSTRUCTED bus=" + bus.getClass().getName());
  }
}
