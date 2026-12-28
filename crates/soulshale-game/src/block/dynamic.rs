//! Generic block entity of blocks registered at runtime by mods (the dynamic registry filled
//! from the NeoForge bridge). Mod-specific behaviour (Create kinetics, menus, recipes) is not
//! implemented; the block entity keeps its NBT fields verbatim and its generic ticker counts
//! game ticks in block ticking chunks.

use soulshale_base::BlockPos;
use soulshale_data::block::BlockState;

use crate::state::level::Level;
use crate::state::level::block_entity::BlockEntity;

/// `BlockEntityTicker` of every dynamic block entity: advances the tick counter.
pub fn tick(level: &mut Level, pos: BlockPos, _state: BlockState) {
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.ticks = entity.ticks.wrapping_add(1);
    }
}
