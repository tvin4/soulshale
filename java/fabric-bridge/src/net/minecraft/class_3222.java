package net.minecraft;

import java.util.UUID;
import net.minecraft.server.MinecraftServer;

/**
 * Minimal intermediary {@code ServerPlayer} ({@code net.minecraft.class_3222}) for the network
 * bridge: it carries a synthetic UUID/name and its play network handler
 * ({@code field_13987}) so {@code ServerPlayNetworking.send(player, payload)} reaches the bridge.
 */
public class class_3222 {
  /** {@code ServerPlayer.connection}. */
  public class_3244 field_13987;
  /** {@code ServerPlayer.server}. */
  public MinecraftServer field_13995;
  private String bridgeName = "Tester";
  private String bridgeUuid = "00000000-0000-0000-0000-000000000001";

  public class_3222() {
    this.field_13995 = new MinecraftServer();
    this.field_13987 =
        new class_3244(this.field_13995, new class_2535(class_2598.SERVERBOUND), this, null);
  }

  public class_3222(String name, String uuid) {
    this();
    this.bridgeName = name;
    this.bridgeUuid = uuid;
  }

  /** {@code ServerPlayer.getDisplayName()}. */
  public class_2561 method_5476() {
    return null;
  }

  /** {@code ServerPlayer.getUuid()}. */
  public UUID method_5667() {
    try {
      return UUID.fromString(bridgeUuid);
    } catch (IllegalArgumentException e) {
      return UUID.fromString("00000000-0000-0000-0000-000000000001");
    }
  }

  public String bridgeName() {
    return bridgeName;
  }

  public String bridgeUuid() {
    return bridgeUuid;
  }
}
