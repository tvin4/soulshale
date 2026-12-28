package dev.soulshale.fabric.bridge;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.class_2540;
import net.minecraft.class_2596;
import net.minecraft.class_2658;
import net.minecraft.class_2960;
import net.minecraft.class_3222;
import net.minecraft.class_3244;
import net.minecraft.class_8710;
import net.minecraft.server.MinecraftServer;

/**
 * Bridge between the published Fabric Networking API (when a mod brings
 * {@code fabric-networking-api-v1}) and the Soulshale host. The Fabric API classes are looked up
 * reflectively because the module is optional at compile time.
 *
 * <ul>
 *   <li>{@link #channels()}: the play C2S payload types registered in
 *       {@code PayloadTypeRegistry.playC2S()} and the channels with a global receiver;
 *   <li>{@link #receive(String, String, String, String)}: decodes raw payload bytes with the
 *       registered codec and invokes the registered {@code ServerPlayNetworking} global receiver
 *       with a context backed by the bridge's server/player stubs.
 * </ul>
 */
public final class FabricNetworking {
  private static final MinecraftServer SERVER = new MinecraftServer();

  private FabricNetworking() {}

  /** Lists the registered payload types (play C2S) and global receiver channels. */
  public static Map<String, Object> channels() {
    Map<String, Object> out = new LinkedHashMap<>();
    try {
      Class<?> registryType =
          Class.forName("net.fabricmc.fabric.impl.networking.PayloadTypeRegistryImpl");
      Object c2s = registryType.getField("PLAY_C2S").get(null);
      Field typesField = registryType.getDeclaredField("packetTypes");
      typesField.setAccessible(true);
      Map<?, ?> types = (Map<?, ?>) typesField.get(c2s);
      List<String> typeNames = new ArrayList<>();
      for (Object key : types.keySet()) {
        typeNames.add(String.valueOf(key));
      }
      typeNames.sort(String::compareTo);
      out.put("types", typeNames);

      Class<?> serverNetworking =
          Class.forName("net.fabricmc.fabric.impl.networking.server.ServerNetworkingImpl");
      Object play = serverNetworking.getField("PLAY").get(null);
      Object handlers = play.getClass().getMethod("getChannels").invoke(play);
      List<String> receiverNames = new ArrayList<>();
      if (handlers instanceof Set<?> set) {
        for (Object key : set) {
          receiverNames.add(String.valueOf(key));
        }
      }
      receiverNames.sort(String::compareTo);
      out.put("receivers", receiverNames);
    } catch (ClassNotFoundException e) {
      out.put("available", false);
      return out;
    } catch (ReflectiveOperationException | RuntimeException e) {
      throw new IllegalStateException("Fabric networking channel listing failed: " + e, e);
    }
    out.put("available", true);
    return out;
  }

  /** Decodes {@code hexData} for {@code channel} and calls its global receiver. */
  public static Map<String, Object> receive(
      String channel, String hexData, String playerName, String playerUuid) {
    Map<String, Object> out = new LinkedHashMap<>();
    try {
      Class<?> serverNetworking =
          Class.forName("net.fabricmc.fabric.impl.networking.server.ServerNetworkingImpl");
      Object play = serverNetworking.getField("PLAY").get(null);
      class_2960 id = class_2960.method_60654(channel);
      Object handler = play.getClass().getMethod("getHandler", class_2960.class).invoke(play, id);
      if (handler == null) {
        out.put("handled", false);
        return out;
      }
      Class<?> registryType =
          Class.forName("net.fabricmc.fabric.impl.networking.PayloadTypeRegistryImpl");
      Object c2s = registryType.getField("PLAY_C2S").get(null);
      Object type =
          registryType.getMethod("get", class_2960.class).invoke(c2s, id);
      if (type == null) {
        out.put("handled", false);
        out.put("error", "no play C2S payload type registered for " + channel);
        return out;
      }
      // class_8710$class_9155 is the bridge's intermediary TypeAndCodec stub.
      class_8710.class_9155<?, ?> typeAndCodec = (class_8710.class_9155<?, ?>) type;
      @SuppressWarnings("unchecked")
      net.minecraft.class_9139<class_2540, Object> codec =
          (net.minecraft.class_9139<class_2540, Object>) typeAndCodec.comp_2244();
      class_2540 buf = new class_2540(io.netty.buffer.Unpooled.wrappedBuffer(fromHex(hexData)));
      Object payload = codec.decode(buf);

      class_3222 player = new class_3222(playerName, playerUuid);
      Class<?> contextType =
          Class.forName("net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking$Context");
      Class<?> senderType =
          Class.forName("net.fabricmc.fabric.api.networking.v1.PacketSender");
      Object sender =
          Proxy.newProxyInstance(
              senderType.getClassLoader(),
              new Class<?>[] {senderType},
              (proxy, method, args) -> defaultValue(method.getReturnType()));
      Object context =
          Proxy.newProxyInstance(
              contextType.getClassLoader(),
              new Class<?>[] {contextType},
              (proxy, method, args) ->
                  switch (method.getName()) {
                    case "server" -> SERVER;
                    case "player" -> player;
                    case "responseSender" -> sender;
                    default -> defaultValue(method.getReturnType());
                  });
      Method receive = handler.getClass().getMethod("receive", class_8710.class, contextType);
      receive.setAccessible(true);
      receive.invoke(handler, payload, context);
      out.put("handled", true);
      out.put("payload", String.valueOf(payload));
    } catch (ClassNotFoundException e) {
      out.put("available", false);
      return out;
    } catch (ReflectiveOperationException | RuntimeException e) {
      Throwable cause = e.getCause() == null ? e : e.getCause();
      throw new IllegalStateException("Fabric networking receive on " + channel + " failed: " + cause, e);
    }
    return out;
  }

  /**
   * Called from {@code class_3244.method_14364} when a mod sends a custom payload packet through
   * {@code ServerPlayNetworking.send(player, payload)}: encodes the payload with its registered
   * PLAY S2C codec and asks the Rust host to send it to the player on the plugin channel.
   */
  public static void sendPacket(class_3244 handler, class_2596<?> packet) {
    if (!(packet instanceof class_2658 custom)) {
      return;
    }
    class_8710 payload = custom.comp_1646();
    if (payload == null || payload.method_56479() == null) {
      return;
    }
    class_2960 id = payload.method_56479().comp_2242();
    class_3222 player = handler == null ? null : handler.field_14140;
    String uuid = player == null ? "" : player.bridgeUuid();
    String name = player == null ? "" : player.bridgeName();
    try {
      Class<?> registryType =
          Class.forName("net.fabricmc.fabric.impl.networking.PayloadTypeRegistryImpl");
      Object s2c = registryType.getField("PLAY_S2C").get(null);
      Object type = registryType.getMethod("get", class_2960.class).invoke(s2c, id);
      if (type == null) {
        BridgeServer.log(
            "warn", "no play S2C payload type registered for " + id + "; payload not sent");
        return;
      }
      class_8710.class_9155<?, ?> typeAndCodec = (class_8710.class_9155<?, ?>) type;
      @SuppressWarnings("unchecked")
      net.minecraft.class_9139<class_2540, Object> codec =
          (net.minecraft.class_9139<class_2540, Object>) typeAndCodec.comp_2244();
      io.netty.buffer.ByteBuf raw = io.netty.buffer.Unpooled.buffer();
      class_2540 buf = new class_2540(raw);
      codec.encode(buf, payload);
      byte[] bytes = new byte[raw.readableBytes()];
      raw.readBytes(bytes);
      Map<String, Object> params = new LinkedHashMap<>();
      params.put("uuid", uuid);
      params.put("name", name);
      params.put("channel", id.toString());
      params.put("hex", toHex(bytes));
      BridgeRuntime.hostCall("host.plugin_message", params);
    } catch (ClassNotFoundException e) {
      BridgeServer.log("warn", "Fabric networking API is not loaded; payload not sent");
    } catch (ReflectiveOperationException | RuntimeException e) {
      throw new IllegalStateException("Fabric networking send on " + id + " failed: " + e, e);
    }
  }

  private static String toHex(byte[] bytes) {
    StringBuilder out = new StringBuilder(bytes.length * 2);
    for (byte b : bytes) {
      out.append(Character.forDigit((b >> 4) & 0xF, 16));
      out.append(Character.forDigit(b & 0xF, 16));
    }
    return out.toString();
  }

  private static Object defaultValue(Class<?> type) {
    if (type == boolean.class) {
      return false;
    }
    if (type == byte.class) {
      return (byte) 0;
    }
    if (type == short.class) {
      return (short) 0;
    }
    if (type == int.class) {
      return 0;
    }
    if (type == long.class) {
      return 0L;
    }
    if (type == float.class) {
      return 0.0f;
    }
    if (type == double.class) {
      return 0.0;
    }
    if (type == char.class) {
      return '\0';
    }
    return null;
  }

  private static byte[] fromHex(String hex) {
    if ((hex.length() & 1) != 0) {
      throw new IllegalArgumentException("odd hex length");
    }
    byte[] out = new byte[hex.length() / 2];
    for (int i = 0; i < out.length; i++) {
      int high = Character.digit(hex.charAt(i * 2), 16);
      int low = Character.digit(hex.charAt(i * 2 + 1), 16);
      if (high < 0 || low < 0) {
        throw new IllegalArgumentException("invalid hex digit");
      }
      out[i] = (byte) ((high << 4) | low);
    }
    return out;
  }
}
