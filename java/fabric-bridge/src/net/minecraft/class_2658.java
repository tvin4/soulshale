package net.minecraft;

import java.util.List;

/** Minimal intermediary {@code ClientboundCustomPayloadPacket} ({@code net.minecraft.class_2658}). */
public class class_2658 implements class_2596<class_2658> {
  static {
    // The two createCodec call shapes Fabric networking's CustomPayloadS2CPacketMixin wraps;
    // guarded so the prototype never runs the wrapper (which expects Fabric's payload codec).
    if (Boolean.getBoolean("soulshale.networking.unused")) {
      class_8710.method_56485(null, List.of());
      class_8710.method_56485(null, List.of());
    }
  }

  private final class_8710 payload;

  public class_2658(class_8710 payload) {
    this.payload = payload;
  }

  /** {@code ClientboundCustomPayloadPacket.payload()}. */
  public class_8710 comp_1646() {
    return payload;
  }
}
