package net.minecraft;

import java.util.function.Function;
import java.util.function.UnaryOperator;

/**
 * Minimal intermediary {@code StreamCodec} ({@code net.minecraft.class_9139}) with the static
 * factories mods and Fabric API payload codecs use: {@code of}, {@code ofMember}, {@code unit},
 * {@code map}, {@code apply}, {@code recursive} and the {@code cast()} default method
 * ({@code method_56430}).
 */
public interface class_9139<B, V> extends class_9142<B, V>, class_9141<B, V> {
  /** {@code StreamCodec.of(encoder, decoder)}. */
  static <B, V> class_9139<B, V> of(class_9142<B, V> encoder, class_9141<B, V> decoder) {
    return new class_9139<B, V>() {
      @Override
      public void encode(B buf, V value) {
        encoder.encode(buf, value);
      }

      @Override
      public V decode(B buf) {
        return decoder.decode(buf);
      }
    };
  }

  /** {@code StreamCodec.ofMember(encoder, decoder)}. */
  static <B, V> class_9139<B, V> ofMember(class_9143<B, V> encoder, class_9141<B, V> decoder) {
    return new class_9139<B, V>() {
      @Override
      public void encode(B buf, V value) {
        encoder.encode(value, buf);
      }

      @Override
      public V decode(B buf) {
        return decoder.decode(buf);
      }
    };
  }

  /** {@code StreamCodec.unit(value)}. */
  static <B, V> class_9139<B, V> unit(V value) {
    return new class_9139<B, V>() {
      @Override
      public void encode(B buf, V ignored) {}

      @Override
      public V decode(B buf) {
        return value;
      }
    };
  }

  /** {@code StreamCodec.map(from, to)}. */
  default <O> class_9139<B, O> map(
      Function<? super V, ? extends O> from, Function<? super O, ? extends V> to) {
    class_9139<B, V> self = this;
    return new class_9139<B, O>() {
      @Override
      public void encode(B buf, O value) {
        self.encode(buf, to.apply(value));
      }

      @Override
      public O decode(B buf) {
        return from.apply(self.decode(buf));
      }
    };
  }

  /** {@code StreamCodec.cast()} ({@code method_56430}). */
  @SuppressWarnings("unchecked")
  default <S extends B> class_9139<S, V> method_56430() {
    return (class_9139<S, V>) this;
  }

  /** {@code StreamCodec.recursive(operator)}. */
  static <B, V> class_9139<B, V> method_58024(UnaryOperator<class_9139<B, V>> operator) {
    final class Holder implements class_9139<B, V> {
      class_9139<B, V> inner;

      @Override
      public void encode(B buf, V value) {
        inner.encode(buf, value);
      }

      @Override
      public V decode(B buf) {
        return inner.decode(buf);
      }
    }
    Holder holder = new Holder();
    holder.inner = operator.apply(holder);
    return holder;
  }
}
