package net.minecraft;

import java.util.Objects;

/**
 * Minimal intermediary-named {@code ResourceLocation} ({@code net.minecraft.class_2960}) for
 * Fabric API classes that use identifiers before a full Minecraft layer exists.
 *
 * <p>This is the first class of the {@code net.minecraft} compatibility layer: Fabric API base's
 * event phases use {@code fromNamespaceAndPath} and equality of identifiers. The method names are
 * the intermediary names published for Minecraft 1.21.1, so published Fabric mods and Fabric API
 * modules link without recompilation.
 */
public final class class_2960 implements Comparable<class_2960> {
  public static final String field_33381 = "minecraft";
  public static final char field_33380 = ':';

  private final String namespace;
  private final String path;

  public class_2960(String namespace, String path) {
    if (namespace == null || !validNamespace(namespace)) {
      throw new IllegalArgumentException("Non [a-z0-9_.-] character in namespace of location: " + namespace);
    }
    if (path == null || !validPath(path)) {
      throw new IllegalArgumentException("Non [a-z0-9/._-] character in path of location: " + path);
    }
    this.namespace = namespace;
    this.path = path;
  }

  private static boolean validNamespace(String value) {
    if (value.isEmpty()) {
      return false;
    }
    for (int i = 0; i < value.length(); i++) {
      char c = value.charAt(i);
      if (!(c == '_' || c == '-' || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.')) {
        return false;
      }
    }
    return true;
  }

  private static boolean validPath(String value) {
    if (value.isEmpty()) {
      return false;
    }
    for (int i = 0; i < value.length(); i++) {
      char c = value.charAt(i);
      if (!(c == '_' || c == '-' || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')
          || c == '.' || c == '/')) {
        return false;
      }
    }
    return true;
  }

  /** {@code ResourceLocation.fromNamespaceAndPath(namespace, path)}. */
  public static class_2960 method_60655(String namespace, String path) {
    return new class_2960(namespace, path);
  }

  /** {@code ResourceLocation.withDefaultNamespace(path)}. */
  public static class_2960 method_60656(String path) {
    return new class_2960(field_33381, path);
  }

  /** {@code ResourceLocation.parse(location)}. */
  public static class_2960 method_60654(String location) {
    int separator = location.indexOf(field_33380);
    if (separator < 0) {
      return new class_2960(field_33381, location);
    }
    return new class_2960(location.substring(0, separator), location.substring(separator + 1));
  }

  /** {@code ResourceLocation.tryParse(location)}: {@code null} for an invalid identifier. */
  public static class_2960 method_12829(String location) {
    try {
      return method_60654(location);
    } catch (RuntimeException e) {
      return null;
    }
  }

  /** {@code ResourceLocation.getNamespace()}. */
  public String method_12836() {
    return namespace;
  }

  /** {@code ResourceLocation.getPath()}. */
  public String method_12832() {
    return path;
  }

  /** {@code ResourceLocation.toLanguageKey()}. */
  public String method_42094() {
    return namespace + "." + path.replace('/', '.');
  }

  @Override
  public String toString() {
    return namespace + field_33380 + path;
  }

  @Override
  public boolean equals(Object other) {
    if (this == other) {
      return true;
    }
    if (!(other instanceof class_2960 location)) {
      return false;
    }
    return namespace.equals(location.namespace) && path.equals(location.path);
  }

  @Override
  public int hashCode() {
    return 31 * namespace.hashCode() + path.hashCode();
  }

  @Override
  public int compareTo(class_2960 other) {
    int pathCompare = path.compareTo(other.path);
    return pathCompare != 0 ? pathCompare : namespace.compareTo(other.namespace);
  }
}
