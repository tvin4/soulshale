package net.minecraft;

import java.util.Objects;
import java.util.function.Consumer;

/** Minimal intermediary {@code ConfigurationTask} ({@code net.minecraft.class_8605}). */
public interface class_8605 {
  class_8606 method_52375();

  void method_52376(Consumer<class_8606> callback);

  /** {@code ConfigurationTask.Type}. */
  final class class_8606 {
    private final String id;

    public class_8606(String id) {
      this.id = id;
    }

    public String comp_1576() {
      return id;
    }

    @Override
    public boolean equals(Object other) {
      return other instanceof class_8606 type && id.equals(type.id);
    }

    @Override
    public int hashCode() {
      return Objects.hashCode(id);
    }

    @Override
    public String toString() {
      return id;
    }
  }
}
