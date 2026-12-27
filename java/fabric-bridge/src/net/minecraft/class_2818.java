package net.minecraft;

import java.util.HashMap;
import java.util.Map;

/**
 * Minimal intermediary {@code LevelChunk} ({@code net.minecraft.class_2818}) with the shape
 * Fabric API's lifecycle {@code WorldChunkMixin} injects into: block entity load/unload events on
 * {@code setBlockEntity}, {@code removeBlockEntity} and {@code getBlockEntity}.
 */
public class class_2818 {
  /** {@code LevelChunk.EntityCreationType} ({@code class_2818$class_2819}). */
  public enum class_2819 {
    IMMEDIATE,
    CHECK
  }

  private class_1937 level = new class_1937();
  private final Map<class_2338, class_2586> blockEntities = new HashMap<>();

  /** {@code LevelChunk.getLevel}. */
  public class_1937 method_12200() {
    return level;
  }

  /** {@code LevelChunk.getBlockEntities}. */
  public Map<class_2338, class_2586> method_12214() {
    return blockEntities;
  }

  /** {@code LevelChunk.setLoadedToWorld}. */
  public void method_12226(boolean loaded) {}

  /** {@code LevelChunk.createBlockEntity}. */
  public class_2586 method_12208(class_2338 pos) {
    return null;
  }

  /** {@code LevelChunk.getBlockEntity(BlockPos, EntityCreationType)}. */
  public class_2586 method_12201(class_2338 pos, class_2819 type) {
    class_2586 blockEntity = this.blockEntities.get(pos);
    if (blockEntity == null && type == class_2819.IMMEDIATE) {
      blockEntity = this.method_12208(pos);
    }
    if (blockEntity != null && blockEntity.method_11015()) {
      this.blockEntities.remove(pos);
      return null;
    }
    return blockEntity;
  }

  /** {@code LevelChunk.setBlockEntity}. */
  public void method_12007(class_2586 blockEntity) {
    class_2338 pos = blockEntity.method_11016();
    class_2586 old = this.blockEntities.put(pos, blockEntity);
    if (old != null && old != blockEntity) {
      old.method_11012();
    }
  }

  /** {@code LevelChunk.removeBlockEntity}. */
  public void method_12041(class_2338 pos) {
    class_2586 blockEntity = this.blockEntities.remove(pos);
    if (blockEntity != null) {
      blockEntity.method_11012();
    }
  }
}
