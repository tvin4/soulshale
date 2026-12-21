// Copyright Hannes Thöne. Licensed under the Apache License, Version 2.0.
package dev.soulshale.extractor;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.lang.reflect.Method;
import java.util.Map;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.properties.Property;
import net.minecraft.world.level.material.Fluid;
import net.minecraft.world.level.material.FluidState;

/**
 * Fluid states in the order of their global ids. The extractor runs against the current jar and
 * older ones (the 1.21.1 back-port), so the facts whose API changed are read both ways:
 * {@code isFalling()} appeared in 1.21.2 (before, {@code falling} is a property of flowing
 * fluids), and {@code getValues()} returns a map of property to value before 1.21.2 and a
 * collection of property values from then on.
 */
final class Fluids {
  private Fluids() {}

  static JsonArray extract() {
    JsonArray out = new JsonArray();
    for (int id = 0; id < Fluid.FLUID_STATE_REGISTRY.size(); id++) {
      FluidState s = Fluid.FLUID_STATE_REGISTRY.byId(id);
      JsonObject o = new JsonObject();
      o.addProperty("id", id);
      o.addProperty("fluid", BuiltInRegistries.FLUID.getKey(s.getType()).toString());
      o.addProperty("amount", s.getAmount());
      o.addProperty("source", s.isSource());
      o.addProperty("falling", falling(s));
      o.addProperty("own_height", s.getOwnHeight());
      o.addProperty("random_ticks", s.isRandomlyTicking());
      o.addProperty("explosion_resistance", s.getExplosionResistance());
      o.addProperty("block_state", Block.getId(s.createLegacyBlock()));
      JsonObject props = new JsonObject();
      properties(s, props);
      o.add("properties", props);
      out.add(o);
    }
    return out;
  }

  private static boolean falling(FluidState s) {
    try {
      return (Boolean) FluidState.class.getMethod("isFalling").invoke(s);
    } catch (NoSuchMethodException e) {
      return Boolean.TRUE.equals(propertyValue(s, "falling"));
    } catch (ReflectiveOperationException e) {
      throw new IllegalStateException("FluidState.isFalling", e);
    }
  }

  /** The value of the fluid state's property with this name, or null without one. */
  private static Object propertyValue(FluidState s, String name) {
    for (Property<?> p : s.getProperties()) {
      if (p.getName().equals(name)) {
        return valueOf(s, p);
      }
    }
    return null;
  }

  @SuppressWarnings({"unchecked", "rawtypes"})
  private static Object valueOf(FluidState s, Property<?> p) {
    return s.getValue((Property) p);
  }

  @SuppressWarnings({"unchecked", "rawtypes"})
  private static void properties(FluidState s, JsonObject props) {
    Object values = s.getValues();
    if (values instanceof Map<?, ?> map) {
      // Up to 1.21.1: Property -> Comparable value.
      for (Map.Entry<?, ?> e : map.entrySet()) {
        Property p = (Property) e.getKey();
        props.addProperty(p.getName(), p.getName((Comparable) e.getValue()));
      }
      return;
    }
    // Newer versions: a stream or collection of property values with `property()` and
    // `valueName()`.
    Iterable<?> items;
    if (values instanceof Iterable<?> iterable) {
      items = iterable;
    } else if (values instanceof java.util.stream.Stream<?> stream) {
      items = stream.toList();
    } else {
      throw new IllegalStateException("unexpected fluid property values " + values.getClass());
    }
    for (Object v : items) {
      try {
        Method property = v.getClass().getMethod("property");
        Method valueName = v.getClass().getMethod("valueName");
        Object p = property.invoke(v);
        String name = (String) p.getClass().getMethod("getName").invoke(p);
        props.addProperty(name, (String) valueName.invoke(v));
      } catch (ReflectiveOperationException e) {
        throw new IllegalStateException("fluid property value", e);
      }
    }
  }
}
