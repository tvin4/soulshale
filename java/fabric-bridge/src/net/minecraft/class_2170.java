package net.minecraft;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.arguments.ArgumentType;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import com.mojang.brigadier.builder.RequiredArgumentBuilder;

/**
 * Minimal intermediary-named {@code Commands} holder ({@code net.minecraft.class_2170}) for
 * Fabric command mods. The published {@code fabric-command-api-v2} Mixin injects into the
 * constructor's {@code CommandDispatcher.setConsumer} call and shadows {@code field_9832}, so
 * this class has the same constructor signature, final dispatcher field and setConsumer call as
 * Minecraft 1.21.1. Fabric API's {@code CommandRegistrationCallback} then runs through the real
 * Mixin instead of a bridge-side reimplementation.
 */
public final class class_2170 {
  public enum class_5364 {
    ALL,
    DEDICATED,
    INTEGRATED;

    /** Intermediary aliases of the 1.21.1 enum constants (`CommandSelection.*`). */
    public static final class_5364 field_25419 = ALL;
    public static final class_5364 field_25420 = DEDICATED;
    public static final class_5364 field_25421 = INTEGRATED;

    /** {@code CommandSelection.values()}. */
    public static class_5364[] method_36791() {
      return new class_5364[] {ALL, DEDICATED, INTEGRATED};
    }
  }

  @SuppressWarnings("unused")
  private final CommandDispatcher<class_2168> field_9832;

  public class_2170(class_5364 environment, class_7157 registryAccess) {
    this.field_9832 = new CommandDispatcher<>();
    this.field_9832.setConsumer((context, success, result) -> {});
    class_3012.method_13008(this.field_9832);
  }

  /** {@code Commands.literal(String)}. */
  public static LiteralArgumentBuilder<class_2168> method_9247(String name) {
    return LiteralArgumentBuilder.literal(name);
  }

  /** {@code Commands.argument(String, ArgumentType)}. */
  public static <T> RequiredArgumentBuilder<class_2168, T> method_9244(
      String name, ArgumentType<T> type) {
    return RequiredArgumentBuilder.argument(name, type);
  }

  /** {@code Commands.getDispatcher()}. */
  public CommandDispatcher<class_2168> method_9235() {
    return field_9832;
  }
}
