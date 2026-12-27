package net.minecraft;

/**
 * Minimal intermediary {@code BlockEntity} ({@code net.minecraft.class_2586}) with the removed
 * flag and position used by Fabric API's lifecycle block entity events.
 */
public class class_2586 {
  private final class_2338 position = new class_2338();
  private boolean removed;

  /** {@code BlockEntity.getBlockPos}. */
  public class_2338 method_11016() {
    return position;
  }

  /** {@code BlockEntity.setRemoved} (called {@code markRemoved} by the event mixins). */
  public void markRemoved() {
    this.method_11012();
  }

  /** {@code BlockEntity.setRemoved}. */
  public void method_11012() {
    this.removed = true;
  }

  /** {@code BlockEntity.isRemoved}. */
  public boolean method_11015() {
    return removed;
  }
}
