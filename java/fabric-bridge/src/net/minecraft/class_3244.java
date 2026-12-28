package net.minecraft;

import java.util.List;
import net.minecraft.server.MinecraftServer;

/**
 * Minimal intermediary {@code ServerGamePacketListenerImpl} ({@code net.minecraft.class_3244})
 * with the constructor/members Fabric networking's {@code ServerPlayNetworkHandlerMixin} targets;
 * outgoing custom payload packets ({@code class_2596}) are handed to {@code FabricNetworking}.
 */
public class class_3244 extends class_8609 {
  /** {@code ServerGamePacketListenerImpl.player}. */
  public class_3222 field_14140;

  public class_3244(
      MinecraftServer server, class_2535 connection, class_3222 player, class_8792 cookie) {
    super(server, connection, cookie);
    this.field_14140 = player;
  }

  @Override
  public void method_52392(class_2817 packet) {}

  /** {@code ServerGamePacketListenerImpl.getPlayer()}. */
  public class_3222 method_32311() {
    return field_14140;
  }

  /** {@code ServerGamePacketListenerImpl.send(Packet)}. */
  public void method_14364(class_2596<?> packet) {
    dev.soulshale.fabric.bridge.FabricNetworking.sendPacket(this, packet);
  }

  public MinecraftServer bridgeServer() {
    return field_45012;
  }
}
