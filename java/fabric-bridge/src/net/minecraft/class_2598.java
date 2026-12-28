package net.minecraft;

/** Minimal intermediary {@code PacketFlow} ({@code net.minecraft.class_2598}). */
public enum class_2598 {
  SERVERBOUND("serverbound"),
  CLIENTBOUND("clientbound");

  public static final class_2598 field_11941 = SERVERBOUND;
  public static final class_2598 field_11942 = CLIENTBOUND;

  private final String id;

  class_2598(String id) {
    this.id = id;
  }

  /** {@code PacketFlow.getOpposite()}. */
  public class_2598 method_36146() {
    return this == SERVERBOUND ? CLIENTBOUND : SERVERBOUND;
  }

  /** {@code PacketFlow.id()}. */
  public String method_56444() {
    return id;
  }
}
