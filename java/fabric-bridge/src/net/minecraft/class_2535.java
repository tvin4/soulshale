package net.minecraft;

import io.netty.channel.ChannelHandlerContext;

/**
 * Minimal intermediary {@code Connection} ({@code net.minecraft.class_2535}) with the shape
 * Fabric networking's {@code ClientConnectionMixin} injects into: packet listener field, send
 * counter, {@code sendImmediately}, {@code setPacketListener}, {@code channelInactive} and
 * {@code handleDisconnection}.
 */
public class class_2535 {
  protected class_2547 field_11652;
  protected int field_11656;

  public class_2535(class_2598 flow) {}

  public void method_10747(class_2561 message) {}

  public void method_10752(class_2596<?> packet, class_7648 listener) {}

  public void method_10764(class_2596<?> packet, class_7648 listener, boolean flush) {
    if (flush) {
      field_11656++;
    }
  }

  public boolean method_10756() {
    return true;
  }

  public void method_10760(int compressionThreshold, boolean validate) {}

  public void method_56332(class_9127<?> state, class_2547 listener) {
    this.field_11652 = listener;
  }

  public void channelInactive(ChannelHandlerContext ctx) {}

  public void method_10768() {
    if (field_11652 != null) {
      field_11652.method_10839(null);
    }
  }
}
