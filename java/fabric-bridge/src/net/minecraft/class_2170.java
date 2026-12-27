package net.minecraft;

/**
 * Minimal intermediary-named {@code Commands} holder ({@code net.minecraft.class_2170}). Only the
 * nested {@code CommandSelection} enum is needed to pass the command environment to Fabric API's
 * {@code CommandRegistrationCallback}; the command building methods come later with the
 * Brigadier bridge.
 */
public final class class_2170 {
  public enum class_5364 {
    ALL,
    DEDICATED,
    INTEGRATED
  }

  private class_2170() {}
}
