// Copyright Hannes Thöne. Licensed under the Apache License, Version 2.0.
package dev.soulshale.extractor;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.mojang.serialization.DataResult;
import com.mojang.serialization.JsonOps;
import net.minecraft.core.component.DataComponentMap;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.Item;

/**
 * Item facts the reports lack (the block an item places) and, where the data generator of the
 * running Minecraft version has no per-item component report (1.21.1), the default components
 * of every item, encoded by the game's own codec like the newer generator reports them.
 */
final class Items {
  private Items() {}

  static JsonArray extract() {
    JsonArray out = new JsonArray();
    for (int id = 0; id < BuiltInRegistries.ITEM.size(); id++) {
      Item item = BuiltInRegistries.ITEM.byId(id);
      JsonObject o = new JsonObject();
      o.addProperty("name", BuiltInRegistries.ITEM.getKey(item).toString());
      if (item instanceof BlockItem bi) {
        o.addProperty("block", BuiltInRegistries.BLOCK.getKey(bi.getBlock()).toString());
      }
      addEquipment(item, o);
      addUse(item, o);
      JsonElement components = components(item);
      if (components != null) {
        o.add("components", components);
      }
      out.add(o);
    }
    return out;
  }

  /**
   * The 1.21.1 equipment facts (`Equipable`, removed as components in newer versions):
   * equipment slot, equip sound, right-click swappability and whether armour loses durability
   * when its wearer is hurt. Reflective so the same source compiles against every version.
   */
  private static void addEquipment(Item item, JsonObject o) {
    try {
      Class<?> equipable = Class.forName("net.minecraft.world.item.Equipable");
      Object eq = null;
      if (equipable.isInstance(item)) {
        eq = item;
      } else if (item instanceof BlockItem bi && equipable.isInstance(bi.getBlock())) {
        eq = bi.getBlock();
      }
      if (eq == null) {
        return;
      }
      Object slot = equipable.getMethod("getEquipmentSlot").invoke(eq);
      String slotName;
      try {
        slotName = (String) slot.getClass().getMethod("getName").invoke(slot);
      } catch (ReflectiveOperationException e) {
        slotName = slot.toString().toLowerCase(java.util.Locale.ROOT);
      }
      o.addProperty("equip_slot", slotName);
      o.addProperty("equip_swappable", eq == item);
      String cls = item.getClass().getName();
      o.addProperty("equip_damage_on_hurt", cls.contains("ArmorItem"));
      try {
        Object holder = equipable.getMethod("getEquipSound").invoke(eq);
        Object key = holder.getClass().getMethod("unwrapKey").invoke(holder);
        if (key instanceof java.util.Optional<?> opt && opt.isPresent()) {
          Object rk = opt.get();
          Object loc = rk.getClass().getMethod("location").invoke(rk);
          o.addProperty("equip_sound", loc.toString());
        }
      } catch (ReflectiveOperationException ignored) {
        // no equip sound
      }
    } catch (ReflectiveOperationException | LinkageError ignored) {
      // older/newer versions without Equipable: the component report has the data instead
    }
  }

  /**
   * The 1.21.1 use animation and duration (`Item.getUseAnimation`/`getUseDuration`; 1.21.1 has
   * no `consumable` component). Reflective so the same source compiles against every version.
   */
  private static void addUse(Item item, JsonObject o) {
    try {
      net.minecraft.world.item.ItemStack stack = new net.minecraft.world.item.ItemStack(item);
      Object anim = item.getUseAnimation(stack);
      String animName = anim.toString().toLowerCase(java.util.Locale.ROOT);
      if (!animName.equals("none")) {
        o.addProperty("use_animation", animName);
      }
      for (java.lang.reflect.Method m : item.getClass().getMethods()) {
        if (m.getName().equals("getUseDuration") && m.getParameterCount() == 2) {
          try {
            Object dur = m.invoke(item, stack, null);
            if (dur instanceof Integer d && d > 0 && d < 100000) {
              o.addProperty("use_duration", d);
            }
          } catch (Throwable ignored) {
            // the method needs a living entity
          }
          break;
        }
      }
    } catch (Throwable ignored) {
      // no use data
    }
  }

  /**
   * The item's default components as JSON (component id to value), or null when the running
   * version cannot encode them. Newer versions' data generator writes the same object into
   * {@code reports/minecraft/components/item/<path>.json}; the normaliser prefers that report
   * and falls back to this.
   */
  @SuppressWarnings("unchecked")
  private static JsonElement components(Item item) {
    try {
      DataComponentMap map = item.components();
      com.mojang.serialization.DynamicOps<JsonElement> ops = jsonOps();
      DataResult<JsonElement> encoded = DataComponentMap.CODEC.encodeStart(ops, map);
      return encoded.result().orElse(null);
    } catch (RuntimeException | ReflectiveOperationException | LinkageError e) {
      return null;
    }
  }

  /**
   * Plain JSON ops, or registry-aware ops when the running version offers
   * `RegistryAccess.fromRegistryOfRegistries` and `RegistryOps.create` (1.21.1): components
   * such as `minecraft:tool` hold registry holders (block tags) that need registry access to
   * encode as names.
   */
  private static com.mojang.serialization.DynamicOps<JsonElement> jsonOps()
      throws ReflectiveOperationException {
    Class<?> accessClass = Class.forName("net.minecraft.core.RegistryAccess");
    Object access =
        accessClass
            .getMethod("fromRegistryOfRegistries", net.minecraft.core.Registry.class)
            .invoke(null, BuiltInRegistries.REGISTRY);
    Class<?> opsClass = Class.forName("net.minecraft.resources.RegistryOps");
    Object ops =
        opsClass
            .getMethod(
                "create",
                com.mojang.serialization.DynamicOps.class,
                net.minecraft.core.HolderLookup.Provider.class)
            .invoke(null, JsonOps.INSTANCE, access);
    return (com.mojang.serialization.DynamicOps<JsonElement>) ops;
  }
}
