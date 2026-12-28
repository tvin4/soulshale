package net.minecraft;

import java.util.List;

/** Minimal intermediary {@code ServerboundCustomPayloadPacket} ({@code net.minecraft.class_2817}). */
public class class_2817 implements class_2596<class_2817> {
  static {
    // The call shape Fabric networking's CustomPayloadC2SPacketMixin wraps; guarded so the
    // prototype never executes the wrapper (which expects Fabric's custom payload codec).
    if (Boolean.getBoolean("soulshale.networking.unused")) {
      class_8710.method_56485(null, List.of());
    }
  }

  private final class_8710 payload;

  public class_2817(class_8710 payload) {
    this.payload = payload;
  }

  /** {@code ServerboundCustomPayloadPacket.payload()}. */
  public class_8710 comp_1647() {
    return payload;
  }
}
