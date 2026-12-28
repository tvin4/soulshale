package dev.soulshale.officialbridge;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.mojang.brigadier.arguments.StringArgumentType;
import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.ResourceLocationArgument;
import net.minecraft.commands.arguments.coordinates.BlockPosArgument;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.ResourceLocation;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.inventory.MenuType;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.BlockEntityType;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.RegisterCommandsEvent;
import net.neoforged.neoforge.event.server.ServerStartedEvent;

/**
 * Soulshale companion mod for the official NeoForge backend.
 *
 * <p>It does not change Create or any other mod. On server start it writes the registered
 * NeoForge/vanilla/modded registry names to {@code soulshale-bridge/registry.json}; the console
 * command {@code soulshale-bridge dump <from> <to>} writes the block states (and block entity
 * types/NBT) of a loaded box to {@code soulshale-bridge/world.json}, so Soulshale's plugin can
 * read what the official backend actually registered and placed.
 */
@Mod("soulshale_bridge")
public final class OfficialBridgeMod {
  private static final Gson GSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();
  private static final Path BRIDGE_DIR = Path.of("soulshale-bridge");
  private static final int MAX_DUMP_BLOCKS = 262_144;

  public OfficialBridgeMod(IEventBus modBus) {
    NeoForge.EVENT_BUS.addListener(OfficialBridgeMod::onServerStarted);
    NeoForge.EVENT_BUS.addListener(OfficialBridgeMod::onRegisterCommands);
  }

  private static void onServerStarted(ServerStartedEvent event) {
    try {
      writeRegistry();
      System.out.println("@@ SOULSHALE_BRIDGE registry=" + BRIDGE_DIR.resolve("registry.json").toAbsolutePath());
    } catch (Throwable t) {
      System.out.println("@@ SOULSHALE_BRIDGE registry_error=" + t);
      t.printStackTrace();
    }
  }

  private static void onRegisterCommands(RegisterCommandsEvent event) {
    var dumpTo =
        Commands.argument("to", BlockPosArgument.blockPos())
            .executes(
                ctx -> {
                  BlockPos from = BlockPosArgument.getLoadedBlockPos(ctx, "from");
                  BlockPos to = BlockPosArgument.getLoadedBlockPos(ctx, "to");
                  ServerLevel level = ctx.getSource().getLevel();
                  int written;
                  try {
                    written = writeWorld(level, from, to);
                  } catch (IOException e) {
                    ctx.getSource()
                        .sendFailure(Component.literal("soulshale-bridge dump failed: " + e));
                    return 0;
                  }
                  if (written < 0) {
                    ctx.getSource()
                        .sendFailure(Component.literal("soulshale-bridge dump box is too large"));
                    return 0;
                  }
                  ctx.getSource()
                      .sendSuccess(
                          () ->
                              Component.literal(
                                  "soulshale-bridge dumped "
                                      + written
                                      + " block(s) to "
                                      + BRIDGE_DIR.resolve("world.json").toAbsolutePath()),
                          false);
                  return 1;
                });
    var dumpFrom = Commands.argument("from", BlockPosArgument.blockPos()).then(dumpTo);
    var dump = Commands.literal("dump").then(dumpFrom);

    var blockState =
        Commands.argument("state", StringArgumentType.greedyString())
            .executes(
                ctx -> {
                  BlockPos pos = BlockPosArgument.getLoadedBlockPos(ctx, "pos");
                  String want = StringArgumentType.getString(ctx, "state").trim();
                  ServerLevel level = ctx.getSource().getLevel();
                  BlockState state = level.getBlockState(pos);
                  ResourceLocation id = BuiltInRegistries.BLOCK.getKey(state.getBlock());
                  String have = formatState(id, state);
                  boolean ok = id.toString().equals(want) || (have + " " + id).contains(want);
                  ctx.getSource()
                      .sendSuccess(
                          () -> Component.literal(ok ? "match" : "mismatch: " + have), false);
                  return ok ? 1 : 0;
                });
    var blockPos =
        Commands.argument("pos", BlockPosArgument.blockPos())
            .executes(
                ctx -> {
                  BlockPos pos = BlockPosArgument.getLoadedBlockPos(ctx, "pos");
                  ServerLevel level = ctx.getSource().getLevel();
                  BlockState state = level.getBlockState(pos);
                  ResourceLocation id = BuiltInRegistries.BLOCK.getKey(state.getBlock());
                  ctx.getSource()
                      .sendSuccess(
                          () ->
                              Component.literal(pos.toShortString() + " " + formatState(id, state)),
                          false);
                  return 1;
                })
            .then(blockState);
    var block = Commands.literal("block").then(blockPos);

    var placeBlock =
        Commands.argument("block", ResourceLocationArgument.id())
            .executes(
                ctx -> {
                  ResourceLocation id = ResourceLocationArgument.getId(ctx, "block");
                  var blockType = BuiltInRegistries.BLOCK.get(id);
                  if (blockType == null) {
                    ctx.getSource().sendFailure(Component.literal("unknown block: " + id));
                    return 0;
                  }
                  ServerLevel level = ctx.getSource().getLevel();
                  BlockPos target = level.getSharedSpawnPos().above(8);
                  BlockState state = blockType.defaultBlockState();
                  level.setBlockAndUpdate(target, state);
                  try {
                    int written = writeWorld(level, target, target);
                    ctx.getSource()
                        .sendSuccess(
                            () ->
                                Component.literal(
                                    "soulshale-bridge placed "
                                        + id
                                        + " at "
                                        + target.toShortString()
                                        + " and dumped "
                                        + written
                                        + " block(s)"),
                            false);
                    return 1;
                  } catch (IOException e) {
                    ctx.getSource()
                        .sendFailure(Component.literal("soulshale-bridge dump failed: " + e));
                    return 0;
                  }
                });
    var place = Commands.literal("place-spawn").then(placeBlock);

    event
        .getDispatcher()
        .register(Commands.literal("soulshale-bridge").then(dump).then(block).then(place));
  }

  private static void writeRegistry() throws IOException {
    Files.createDirectories(BRIDGE_DIR);
    JsonObject root = new JsonObject();
    root.addProperty("bridge_version", "1.0.0");
    root.add("blocks", names(BuiltInRegistries.BLOCK));
    root.add("items", names(BuiltInRegistries.ITEM));
    root.add("block_entities", names(BuiltInRegistries.BLOCK_ENTITY_TYPE));
    root.add("menus", names(BuiltInRegistries.MENU));
    root.add("entity_types", names(BuiltInRegistries.ENTITY_TYPE));
    root.add("fluids", names(BuiltInRegistries.FLUID));
    root.add("attributes", names(BuiltInRegistries.ATTRIBUTE));
    root.add("mob_effects", names(BuiltInRegistries.MOB_EFFECT));
    root.add("recipe_types", names(BuiltInRegistries.RECIPE_TYPE));
    root.add("recipe_serializers", names(BuiltInRegistries.RECIPE_SERIALIZER));
    JsonObject blockProperties = new JsonObject();
    JsonObject blockDefaultStates = new JsonObject();
    JsonObject blockEntitiesOfBlocks = new JsonObject();
    JsonObject blockStressImpacts = new JsonObject();
    JsonObject blockStressCapacities = new JsonObject();
    Method stressImpact = null;
    Method stressCapacity = null;
    try {
      Class<?> stressValues =
          Class.forName("com.simibubi.create.api.stress.BlockStressValues");
      stressImpact = stressValues.getMethod("getImpact", Block.class);
      stressCapacity = stressValues.getMethod("getCapacity", Block.class);
    } catch (ReflectiveOperationException | LinkageError ignored) {
      stressImpact = null;
      stressCapacity = null;
    }
    for (ResourceLocation id : BuiltInRegistries.BLOCK.keySet()) {
      if ("minecraft".equals(id.getNamespace())) {
        continue;
      }
      Block block = BuiltInRegistries.BLOCK.get(id);
      if (block == null) {
        continue;
      }
      if (stressImpact != null) {
        addStress(stressImpact, block, id, blockStressImpacts);
      }
      if (stressCapacity != null) {
        addStress(stressCapacity, block, id, blockStressCapacities);
      }
      BlockState defaultState = block.defaultBlockState();
      JsonObject properties = new JsonObject();
      JsonObject defaults = new JsonObject();
      for (Property<?> property : block.getStateDefinition().getProperties()) {
        addPropertyValues(property, properties);
        addDefaultValue(property, defaultState, defaults);
      }
      if (properties.size() > 0) {
        blockProperties.add(id.toString(), properties);
        blockDefaultStates.add(id.toString(), defaults);
      }
      for (BlockEntityType<?> type : BuiltInRegistries.BLOCK_ENTITY_TYPE) {
        if (type.isValid(defaultState)) {
          ResourceLocation typeId = BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(type);
          if (typeId != null) {
            blockEntitiesOfBlocks.addProperty(id.toString(), typeId.toString());
          }
          break;
        }
      }
    }
    root.add("block_properties", blockProperties);
    root.add("block_default_states", blockDefaultStates);
    root.add("block_entities_of_blocks", blockEntitiesOfBlocks);
    root.add("block_stress_impacts", blockStressImpacts);
    root.add("block_stress_capacities", blockStressCapacities);
    JsonObject officialBlockStates = new JsonObject();
    for (ResourceLocation id : BuiltInRegistries.BLOCK.keySet()) {
      if ("minecraft".equals(id.getNamespace())) {
        continue;
      }
      Block block = BuiltInRegistries.BLOCK.get(id);
      if (block == null) {
        continue;
      }
      JsonArray states = new JsonArray();
      for (BlockState state : block.getStateDefinition().getPossibleStates()) {
        JsonObject entry = new JsonObject();
        entry.addProperty("id", Block.BLOCK_STATE_REGISTRY.getId(state));
        entry.add("properties", stateProperties(state));
        states.add(entry);
      }
      JsonObject info = new JsonObject();
      info.add("default", stateProperties(block.defaultBlockState()));
      info.add("states", states);
      officialBlockStates.add(id.toString(), info);
    }
    root.add("official_block_states", officialBlockStates);
    JsonObject officialItemIds = new JsonObject();
    for (ResourceLocation id : BuiltInRegistries.ITEM.keySet()) {
      if ("minecraft".equals(id.getNamespace())) {
        continue;
      }
      Item item = BuiltInRegistries.ITEM.get(id);
      if (item != null) {
        officialItemIds.addProperty(
            id.toString(), BuiltInRegistries.ITEM.getId(item));
      }
    }
    root.add("official_item_ids", officialItemIds);
    JsonObject officialBlockEntityTypeIds = new JsonObject();
    for (ResourceLocation id : BuiltInRegistries.BLOCK_ENTITY_TYPE.keySet()) {
      if ("minecraft".equals(id.getNamespace())) {
        continue;
      }
      BlockEntityType<?> type = BuiltInRegistries.BLOCK_ENTITY_TYPE.get(id);
      if (type != null) {
        officialBlockEntityTypeIds.addProperty(
            id.toString(), BuiltInRegistries.BLOCK_ENTITY_TYPE.getId(type));
      }
    }
    root.add("official_block_entity_type_ids", officialBlockEntityTypeIds);
    JsonObject officialMenuIds = new JsonObject();
    for (ResourceLocation id : BuiltInRegistries.MENU.keySet()) {
      if ("minecraft".equals(id.getNamespace())) {
        continue;
      }
      MenuType<?> menu = BuiltInRegistries.MENU.get(id);
      if (menu != null) {
        officialMenuIds.addProperty(id.toString(), BuiltInRegistries.MENU.getId(menu));
      }
    }
    root.add("official_menu_ids", officialMenuIds);
    Files.writeString(
        BRIDGE_DIR.resolve("registry.json"),
        GSON.toJson(root),
        StandardCharsets.UTF_8);
  }

  private static <T extends Comparable<T>> void addPropertyValues(
      Property<T> property, JsonObject out) {
    JsonArray values = new JsonArray();
    for (T value : property.getPossibleValues()) {
      values.add(property.getName(value));
    }
    out.add(property.getName(), values);
  }

  /// Exports a Create stress value (impact or capacity) through reflection, so the bridge mod
  /// stays independent of Create at compile time (when Create is absent the class lookup fails).
  private static void addStress(Method getter, Block block, ResourceLocation id, JsonObject out) {
    try {
      Object value = getter.invoke(null, block);
      if (value instanceof Number number) {
        double stress = number.doubleValue();
        if (stress != 0.0 && !Double.isNaN(stress) && !Double.isInfinite(stress)) {
          out.addProperty(id.toString(), stress);
        }
      }
    } catch (ReflectiveOperationException | RuntimeException ignored) {
      // Stress values are optional metadata: a failing lookup leaves the block out.
    }
  }

  private static JsonObject stateProperties(BlockState state) {
    JsonObject props = new JsonObject();
    for (Map.Entry<Property<?>, Comparable<?>> entry : state.getValues().entrySet()) {
      addPropertyValue(entry.getKey(), entry.getValue(), props);
    }
    return props;
  }

  @SuppressWarnings("unchecked")
  private static <T extends Comparable<T>> void addPropertyValue(
      Property<T> property, Comparable<?> value, JsonObject out) {
    out.addProperty(property.getName(), property.getName((T) value));
  }

  private static <T extends Comparable<T>> void addDefaultValue(
      Property<T> property, BlockState state, JsonObject out) {
    out.addProperty(property.getName(), property.getName(state.getValue(property)));
  }

  private static JsonArray names(Registry<?> registry) {
    List<String> sorted = new ArrayList<>();
    for (ResourceLocation id : registry.keySet()) {
      sorted.add(id.toString());
    }
    Collections.sort(sorted);
    JsonArray array = new JsonArray();
    for (String name : sorted) {
      array.add(name);
    }
    return array;
  }

  private static String formatState(ResourceLocation id, BlockState state) {
    Map<Property<?>, Comparable<?>> values = state.getValues();
    if (values.isEmpty()) {
      return id.toString();
    }
    List<String> parts = new ArrayList<>();
    for (Map.Entry<Property<?>, Comparable<?>> entry : values.entrySet()) {
      parts.add(entry.getKey().getName() + "=" + entry.getValue());
    }
    Collections.sort(parts);
    return id + "[" + String.join(",", parts) + "]";
  }

  /** Writes the block states of the box; returns the count, or -1 when the box is too large. */
  private static int writeWorld(ServerLevel level, BlockPos from, BlockPos to) throws IOException {
    int minX = Math.min(from.getX(), to.getX());
    int minY = Math.min(from.getY(), to.getY());
    int minZ = Math.min(from.getZ(), to.getZ());
    int maxX = Math.max(from.getX(), to.getX());
    int maxY = Math.max(from.getY(), to.getY());
    int maxZ = Math.max(from.getZ(), to.getZ());
    long volume =
        (long) (maxX - minX + 1) * (long) (maxY - minY + 1) * (long) (maxZ - minZ + 1);
    if (volume <= 0 || volume > MAX_DUMP_BLOCKS) {
      return -1;
    }
    JsonObject root = new JsonObject();
    root.addProperty("dimension", level.dimension().location().toString());
    JsonArray fromArray = new JsonArray();
    fromArray.add(minX);
    fromArray.add(minY);
    fromArray.add(minZ);
    root.add("from", fromArray);
    JsonArray toArray = new JsonArray();
    toArray.add(maxX);
    toArray.add(maxY);
    toArray.add(maxZ);
    root.add("to", toArray);
    JsonArray blocks = new JsonArray();
    int count = 0;
    for (int x = minX; x <= maxX; x++) {
      for (int y = minY; y <= maxY; y++) {
        for (int z = minZ; z <= maxZ; z++) {
          BlockPos pos = new BlockPos(x, y, z);
          BlockState state = level.getBlockState(pos);
          if (state.isAir()) {
            continue;
          }
          ResourceLocation id = BuiltInRegistries.BLOCK.getKey(state.getBlock());
          JsonObject block = new JsonObject();
          block.addProperty("x", x);
          block.addProperty("y", y);
          block.addProperty("z", z);
          block.addProperty("block", id.toString());
          block.addProperty("state", formatState(id, state));
          BlockEntity be = level.getBlockEntity(pos);
          if (be != null) {
            ResourceLocation beId =
                BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(be.getType());
            if (beId != null) {
              block.addProperty("block_entity", beId.toString());
            }
            try {
              block.addProperty(
                  "nbt", be.saveWithFullMetadata(level.registryAccess()).toString());
            } catch (Throwable t) {
              block.addProperty("nbt_error", t.toString());
            }
          }
          blocks.add(block);
          count++;
        }
      }
    }
    root.add("blocks", blocks);
    Files.createDirectories(BRIDGE_DIR);
    Files.writeString(
        BRIDGE_DIR.resolve("world.json"),
        GSON.toJson(root),
        StandardCharsets.UTF_8);
    return count;
  }
}
