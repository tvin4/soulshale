package net.minecraft;

/** Minimal intermediary {@code ConnectionProtocol} ({@code net.minecraft.class_2539}). */
public enum class_2539 {
  HANDSHAKING("handshake"),
  PLAY("play"),
  STATUS("status"),
  LOGIN("login"),
  CONFIGURATION("configuration");

  public static final class_2539 field_20590 = HANDSHAKING;
  public static final class_2539 field_20591 = PLAY;
  public static final class_2539 field_20592 = STATUS;
  public static final class_2539 field_20593 = LOGIN;
  public static final class_2539 field_45671 = CONFIGURATION;

  private final String id;

  class_2539(String id) {
    this.id = id;
  }

  /** {@code ConnectionProtocol.id()}. */
  public String method_10785() {
    return id;
  }
}
