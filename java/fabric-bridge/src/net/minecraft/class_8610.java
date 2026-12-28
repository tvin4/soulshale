package net.minecraft;

import com.mojang.authlib.GameProfile;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Queue;
import net.minecraft.server.MinecraftServer;

/**
 * Minimal intermediary {@code ServerConfigurationPacketListenerImpl}
 * ({@code net.minecraft.class_8610}) with the members Fabric networking's configuration mixin
 * shadows and injects into (task queue, sendConfigurations, packet send, game profile).
 */
public class class_8610 extends class_8609 {
  /** {@code ServerConfigurationPacketListenerImpl.currentTask}. */
  protected class_8605 field_45024;
  /** {@code ServerConfigurationPacketListenerImpl.tasksQueue}. */
  protected final Queue<class_8605> field_45023 = new ArrayDeque<>();
  private final List<class_8605> tasks = new ArrayList<>();

  public class_8610() {}

  public class_8610(MinecraftServer server, class_2535 connection, class_8792 cookie) {
    super(server, connection, cookie);
  }

  public void addTask(class_8605 task) {
    tasks.add(task);
    field_45023.add(task);
  }

  public void completeTask(class_8605.class_8606 type) {
    tasks.removeIf(task -> task.method_52375().equals(type));
    method_52406(type);
  }

  @Override
  public void method_52406(class_8605.class_8606 type) {}

  @Override
  public boolean method_48106() {
    return false;
  }

  public void method_14364(class_2596<?> packet) {}

  public void method_52391(class_2596<?> packet, class_7648 listener) {}

  public GameProfile method_52404() {
    return null;
  }

  /** {@code ServerConfigurationPacketListenerImpl.sendConfigurations}. */
  public void method_52409() {}
}
