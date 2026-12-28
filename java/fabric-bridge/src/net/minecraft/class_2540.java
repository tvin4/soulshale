package net.minecraft;

import io.netty.buffer.ByteBuf;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.IntFunction;

/**
 * Minimal intermediary {@code FriendlyByteBuf} ({@code net.minecraft.class_2540}) backed by a
 * real Netty {@link ByteBuf}. Implements the 1.21.1 intermediary methods the Fabric networking
 * API payload codecs and typical mod payload codecs use (var ints, UTF strings, byte/int arrays,
 * collections, booleans).
 */
public class class_2540 {
  /** {@code FriendlyByteBuf.source}. */
  protected final ByteBuf field_11695;

  public class_2540(ByteBuf source) {
    this.field_11695 = source;
  }

  /** {@code FriendlyByteBuf.copy()}. */
  public ByteBuf copy() {
    return field_11695.copy();
  }

  public boolean isReadable() {
    return field_11695.isReadable();
  }

  public int readableBytes() {
    return field_11695.readableBytes();
  }

  public boolean readBoolean() {
    return field_11695.readBoolean();
  }

  public byte readByte() {
    return field_11695.readByte();
  }

  /** {@code writeByte(int)}. */
  public class_2540 method_52997(int value) {
    field_11695.writeByte(value);
    return this;
  }

  /** {@code skipBytes(int)}. */
  public class_2540 method_52994(int length) {
    field_11695.skipBytes(length);
    return this;
  }

  /** {@code writeBytes(byte[])}. */
  public class_2540 method_52983(byte[] bytes) {
    field_11695.writeBytes(bytes);
    return this;
  }

  /** {@code writeBytes(ByteBuf)} / {@code readBytes(ByteBuf)} family. */
  public class_2540 method_52975(ByteBuf source) {
    field_11695.writeBytes(source);
    return this;
  }

  /** {@code writeVarInt(int)}. */
  public class_2540 method_10804(int value) {
    writeVarInt(value);
    return this;
  }

  /** {@code readVarInt()}. */
  public int method_10816() {
    return readVarInt();
  }

  /** {@code writeUtf(String)}. */
  public class_2540 method_10814(String text) {
    writeVarInt(text.length());
    field_11695.writeCharSequence(text, StandardCharsets.UTF_8);
    return this;
  }

  /** {@code readUtf()}. */
  public String method_19772() {
    int max = readVarInt();
    byte[] bytes = new byte[max];
    field_11695.readBytes(bytes);
    return new String(bytes, StandardCharsets.UTF_8);
  }

  /** {@code writeIntArray(int[])}. */
  public class_2540 method_10806(int[] values) {
    writeVarInt(values.length);
    for (int value : values) {
      field_11695.writeInt(value);
    }
    return this;
  }

  /** {@code readIntArray()}. */
  public int[] method_10787() {
    int length = readVarInt();
    int[] values = new int[length];
    for (int i = 0; i < length; i++) {
      values[i] = field_11695.readInt();
    }
    return values;
  }

  /** {@code writeCollection(Collection, StreamEncoder)}. */
  public <T> void method_34062(Collection<T> values, class_9142<class_2540, T> encoder) {
    writeVarInt(values.size());
    for (T value : values) {
      encoder.encode(this, value);
    }
  }

  /** {@code readCollection(IntFunction, StreamDecoder)}. */
  public <T> Collection<T> method_34068(
      IntFunction<? extends Collection<T>> factory, class_9141<class_2540, T> decoder) {
    int size = readVarInt();
    Collection<T> out = factory.apply(size);
    for (int i = 0; i < size; i++) {
      out.add(decoder.decode(this));
    }
    return out;
  }

  /** {@code readMap(IntFunction, StreamDecoder, StreamDecoder)}. */
  public <K, V> Map<K, V> method_34069(
      IntFunction<? extends Map<K, V>> factory,
      class_9141<class_2540, K> keyDecoder,
      class_9141<class_2540, V> valueDecoder) {
    int size = readVarInt();
    Map<K, V> out = factory.apply(size);
    for (int i = 0; i < size; i++) {
      out.put(keyDecoder.decode(this), valueDecoder.decode(this));
    }
    return out;
  }

  private void writeVarInt(int value) {
    while ((value & ~0x7F) != 0) {
      field_11695.writeByte((value & 0x7F) | 0x80);
      value >>>= 7;
    }
    field_11695.writeByte(value);
  }

  private int readVarInt() {
    int result = 0;
    int shift = 0;
    while (true) {
      byte b = field_11695.readByte();
      result |= (b & 0x7F) << shift;
      if ((b & 0x80) == 0) {
        return result;
      }
      shift += 7;
      if (shift >= 35) {
        throw new IllegalStateException("VarInt too long");
      }
    }
  }
}
