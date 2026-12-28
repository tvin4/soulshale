package net.minecraft;

import java.util.Objects;

/**
 * Minimal intermediary {@code CustomPacketPayload} ({@code net.minecraft.class_8710}) with its
 * nested {@code Type} ({@code class_9154}, an id) and {@code TypeAndCodec} ({@code class_9155})
 * records and the {@code codec(StreamMemberEncoder, StreamDecoder)} factory.
 */
public interface class_8710 {
  /** {@code CustomPacketPayload.type()}. */
  class_9154<? extends class_8710> method_56479();

  /** {@code CustomPacketPayload.codec(StreamMemberEncoder, StreamDecoder)}. */
  static <B, T extends class_8710> class_9139<B, T> method_56484(
      class_9143<B, T> encoder, class_9141<B, T> decoder) {
    return class_9139.ofMember(encoder, decoder);
  }

  /** {@code CustomPacketPayload.codec(FallbackProvider, List)} (the dispatch codec). */
  static <B extends class_2540> class_9139<B, class_8710> method_56485(
      class_9153<B> fallback, java.util.List<class_9155<B, ?>> types) {
    return null;
  }

  /** {@code CustomPacketPayload.FallbackProvider}. */
  interface class_9153<B> {}

  /** {@code CustomPacketPayload.Type<T>} (the payload id). */
  final class class_9154<T extends class_8710> {
    private final class_2960 id;

    public class_9154(class_2960 id) {
      this.id = Objects.requireNonNull(id, "id");
    }

    /** {@code Type.id()}. */
    public class_2960 comp_2242() {
      return id;
    }

    @Override
    public boolean equals(Object other) {
      return other instanceof class_9154<?> type && id.equals(type.id);
    }

    @Override
    public int hashCode() {
      return id.hashCode();
    }

    @Override
    public String toString() {
      return "Type[" + id + "]";
    }
  }

  /** {@code CustomPacketPayload.TypeAndCodec<B, T>}. */
  final class class_9155<B, T extends class_8710> {
    private final class_9154<T> type;
    private final class_9139<? super B, T> codec;

    public class_9155(class_9154<T> type, class_9139<? super B, T> codec) {
      this.type = type;
      this.codec = codec;
    }

    /** {@code TypeAndCodec.type()}. */
    public class_9154<T> comp_2243() {
      return type;
    }

    /** {@code TypeAndCodec.codec()}. */
    public class_9139<? super B, T> comp_2244() {
      return codec;
    }
  }
}
