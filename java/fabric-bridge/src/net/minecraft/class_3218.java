package net.minecraft;

import java.util.Collections;
import java.util.function.BooleanSupplier;

/**
 * Minimal intermediary {@code ServerLevel} ({@code net.minecraft.class_3218}) for Fabric API's
 * lifecycle {@code ServerWorldMixin}: {@code tick(BooleanSupplier)} sets the {@code inBlockTick}
 * flag ({@code field_13953}) that the world tick start event injects after, and {@code close()} is
 * the world unload point the server shutdown injection sees.
 */
public class class_3218 extends class_1937 {
  /** {@code ServerLevel.inBlockTick}. */
  public boolean field_13953;

  /** {@code ServerLevel.tick}. */
  public void method_18765(BooleanSupplier flag) {
    this.field_13953 = true;
  }

  /** {@code ServerLevel.getAllEntities}. */
  public Iterable<class_1297> method_27909() {
    return Collections.emptyList();
  }

  /** {@code ServerLevel.close}. */
  public void close() {}
}
