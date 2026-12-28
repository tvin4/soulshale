package net.minecraft;

import net.minecraft.server.MinecraftServer;

/** Minimal intermediary {@code ServerCommonNetworkHandler} ({@code net.minecraft.class_8609}). */
public class class_8609 {
  protected final MinecraftServer field_45012;
  protected final class_2535 field_45013;

  public class_8609() {
    this.field_45012 = null;
    this.field_45013 = null;
  }

  public class_8609(MinecraftServer server, class_2535 connection, class_8792 cookie) {
    this.field_45012 = server;
    this.field_45013 = connection;
  }

  public void method_52392(class_2817 packet) {}

  public void method_52394(class_6374 packet) {}

  public void method_52406(class_8605.class_8606 type) {}

  public boolean method_48106() {
    return false;
  }
}
