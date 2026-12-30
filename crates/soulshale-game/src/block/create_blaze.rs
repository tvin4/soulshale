//! Create's blaze burner (`create:blaze_burner`, block entity type `create:blaze_heater`) as a
//! heat source for basins and a fuel-burning block entity.
//!
//! The native block keeps Create's horizontal `facing` property; the `blaze` heat property is
//! not in the Vanilla `PROPERTIES` table, so the heat level is kept in the block entity fields
//! and the basin reads it from the burner directly below (`heat_level`). It matches
//! `BlazeBurnerBlockEntity.getHeatLevel`: `fuelLevel` 0 (`FuelType.NONE`) is `SMOULDERING`, 1
//! (`NORMAL`) is `FADING` while `burnTimeRemaining / 10000 < 0.0125` and `KINDLED` otherwise, 2
//! (`SPECIAL`) is `SEETHING`; `isCreative` (a creative blaze burner) is treated as `SEETHING`.
//! The block entity stores Create's NBT keys `fuelLevel`, `burnTimeRemaining`, `isCreative`
//! (and passes `Goggles`/`TrainHat` through untouched).
//!
//! Every tick (`tick_blaze`, server side) a non-creative burner burns one tick of fuel:
//! `burnTimeRemaining` counts down, and when it reaches 0 a `SPECIAL` fuel downgrades to
//! `NORMAL` with 5000 ticks left, otherwise the fuel becomes `NONE` with 0 ticks.
//! Right-clicking the burner with a fuel item (`try_insert_fuel`, `BlazeBurnerBlock.useItemOn`
//! / `tryUpdateFuel` for a player) uses Create's rules: blaze cake (`create:blaze_cake`) is
//! `SPECIAL` fuel burning 3200 ticks, other furnace fuels from the recipe fuel table are
//! `NORMAL` with their burn time; fuel cannot downgrade, a real player may extend a `NORMAL`
//! burn up to 10000 ticks, a refill is always possible at 500 ticks or less, and the item is
//! consumed unless the burner is creative.
//!
//! Not simulated: the copper/ambient sounds, particles, goggles/train hat, creative blaze cake
//! heat cycling (`isCreative` counts as `SEETHING`), empty-burner flint-and-steel lighting to
//! `create:lit_blaze_burner`, deployer/fake-player feeding (no overflow) and the client's
//! `blaze` block state (the official default `blaze=none` is rendered while the heat is
//! server-side; Create's `blaze` property is outside the Vanilla property table).

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::HeatLevel;
use soulshale_item::item::ItemStack;
use soulshale_nbt::{Compound, Tag};

use crate::block::create_machine::crafting_remainder;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's blaze burner block and block entity type names.
pub const BLAZE_BURNER: &str = "create:blaze_burner";
pub const BLAZE_HEATER: &str = "create:blaze_heater";
/// Create's `BlazeBurnerBlockEntity` NBT keys.
pub const FUEL_LEVEL_KEY: &str = "fuelLevel";
pub const BURN_TIME_KEY: &str = "burnTimeRemaining";
pub const CREATIVE_KEY: &str = "isCreative";
/// `FuelType` ordinals.
const FUEL_NONE: i32 = 0;
const FUEL_NORMAL: i32 = 1;
const FUEL_SPECIAL: i32 = 2;
/// Superheated fuel burn time of a blaze cake (`superheated_blaze_burner_fuels` data map:
/// 3200 ticks) and the `NORMAL` burn a spent `SPECIAL` fuel leaves behind (5000 ticks).
const BLAZE_CAKE_BURN: i32 = 3200;
const SPECIAL_LEFTOVER_BURN: i32 = 5000;
/// `fuelLevel` / `burnTimeRemaining` thresholds of `getHeatLevel` and `tryUpdateFuel`.
const FADING_THRESHOLD: i32 = 125;
const REFILL_THRESHOLD: i32 = 500;
const NORMAL_MAX_BURN: i32 = 10000;

/// Whether `block` is Create's blaze burner.
#[inline]
pub fn is_blaze_burner(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == BLAZE_BURNER)
}

/// Whether block entity type `kind` is Create's blaze heater.
#[inline]
pub fn is_blaze_kind(kind: u16) -> bool {
    soulshale_data::dynamic::block_entity_name(kind) == Some(BLAZE_HEATER)
}

/// Initializes a fresh blaze heater with Create's default fields (`fuelLevel` 0,
/// `burnTimeRemaining` 0).
pub fn seed(entity: &mut DynamicBlockEntity) {
    if !is_blaze_kind(entity.kind) {
        return;
    }
    if entity.data.get(FUEL_LEVEL_KEY).is_none() {
        entity.data.insert(FUEL_LEVEL_KEY, Tag::Int(FUEL_NONE));
    }
    if entity.data.get(BURN_TIME_KEY).is_none() {
        entity.data.insert(BURN_TIME_KEY, Tag::Int(0));
    }
}

fn int_of(data: &Compound, key: &str, default: i32) -> i32 {
    match data.get(key) {
        Some(Tag::Int(value)) => *value,
        Some(Tag::Short(value)) => i32::from(*value),
        Some(Tag::Byte(value)) => i32::from(*value),
        _ => default,
    }
}

fn bool_of(data: &Compound, key: &str) -> bool {
    match data.get(key) {
        Some(Tag::Byte(value)) => *value != 0,
        Some(Tag::Int(value)) => *value != 0,
        Some(Tag::Short(value)) => *value != 0,
        _ => false,
    }
}

/// `BlazeBurnerBlockEntity.getHeatLevel` for a fuel type and remaining burn time.
fn heat_for(fuel: i32, remaining: i32) -> HeatLevel {
    match fuel {
        FUEL_SPECIAL => HeatLevel::Seething,
        FUEL_NORMAL => {
            if remaining < FADING_THRESHOLD {
                HeatLevel::Fading
            } else {
                HeatLevel::Kindled
            }
        }
        _ => HeatLevel::Smouldering,
    }
}

/// `BlazeBurnerBlockEntity.getHeatLevel` from the block entity fields (`isCreative` counts as
/// `SEETHING` because the native burner keeps no `blaze` block state to cycle).
fn heat_of(data: &Compound) -> HeatLevel {
    if bool_of(data, CREATIVE_KEY) {
        return HeatLevel::Seething;
    }
    heat_for(
        int_of(data, FUEL_LEVEL_KEY, FUEL_NONE),
        int_of(data, BURN_TIME_KEY, 0),
    )
}

/// The heat level a blaze burner at `pos` provides to a basin above it (`HeatLevel::None` when
/// the block is not a blaze burner or has no blaze heater block entity).
pub(crate) fn heat_level(level: &Level, pos: BlockPos) -> HeatLevel {
    if !level.is_loaded(pos) || !is_blaze_burner(level.block(pos).block()) {
        return HeatLevel::None;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return HeatLevel::None;
    };
    if !is_blaze_kind(entity.kind) {
        return HeatLevel::None;
    }
    heat_of(&entity.data)
}

fn write_fuel(entity: &mut DynamicBlockEntity, fuel: i32, remaining: i32) {
    entity.data.insert(FUEL_LEVEL_KEY, Tag::Int(fuel));
    entity.data.insert(BURN_TIME_KEY, Tag::Int(remaining));
}

/// One server tick of a blaze heater (`BlazeBurnerBlockEntity.tick`): burns one tick of fuel.
pub fn tick_blaze(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_blaze_burner(state.block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    if !is_blaze_kind(entity.kind) || bool_of(&entity.data, CREATIVE_KEY) {
        return;
    }
    let old_heat = heat_of(&entity.data);
    let mut fuel = int_of(&entity.data, FUEL_LEVEL_KEY, FUEL_NONE);
    let mut remaining = int_of(&entity.data, BURN_TIME_KEY, 0);
    if remaining > 0 {
        remaining -= 1;
        if remaining > 0 {
            let new_heat = heat_for(fuel, remaining);
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
                write_fuel(entity, fuel, remaining);
            }
            if new_heat != old_heat {
                level.send_block_entity_updated(pos);
            }
            return;
        }
    }
    if fuel == FUEL_SPECIAL {
        fuel = FUEL_NORMAL;
        remaining = SPECIAL_LEFTOVER_BURN;
    } else {
        fuel = FUEL_NONE;
        remaining = 0;
    }
    let new_heat = heat_for(fuel, remaining);
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_fuel(entity, fuel, remaining);
    }
    if new_heat != old_heat {
        level.send_block_entity_updated(pos);
    }
}

/// The fuel type and burn time of `held` (`BlazeBurnerBlockEntity.tryUpdateFuel`): blaze cake
/// is `SPECIAL` with 3200 ticks; other items with a furnace burn time in the recipe fuel table
/// are `NORMAL` with that time. `(0, 0)` when the item is not a fuel.
fn fuel_of(level: &Level, held: &ItemStack) -> (i32, i32) {
    if held.is_empty() {
        return (FUEL_NONE, 0);
    }
    let item = soulshale_data::item::ItemId(held.item);
    if item.name() == "create:blaze_cake" {
        return (FUEL_SPECIAL, BLAZE_CAKE_BURN);
    }
    let burn = level
        .game_data()
        .and_then(|data| data.recipes.fuel(held, false))
        .map_or(0, |fuel| fuel.burn_time);
    if burn > 0 {
        (FUEL_NORMAL, burn)
    } else {
        (FUEL_NONE, 0)
    }
}

/// Feeds `held` to the blaze burner at `pos` (`BlazeBurnerBlock.useItemOn` / `tryInsert` for a
/// real player: `tryUpdateFuel` with overflow allowed). Consumes one item unless `creative`.
/// Returns whether fuel was accepted.
pub(crate) fn try_insert_fuel(
    level: &mut Level,
    pos: BlockPos,
    held: &mut ItemStack,
    creative: bool,
) -> bool {
    if held.is_empty() || !level.is_loaded(pos) || !is_blaze_burner(level.block(pos).block()) {
        return false;
    }
    let (fuel_type, burn) = fuel_of(level, held);
    if fuel_type == FUEL_NONE || burn <= 0 {
        return false;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return false;
    };
    if !is_blaze_kind(entity.kind) || bool_of(&entity.data, CREATIVE_KEY) {
        return false;
    }
    let active = int_of(&entity.data, FUEL_LEVEL_KEY, FUEL_NONE);
    let remaining = int_of(&entity.data, BURN_TIME_KEY, 0);
    if fuel_type < active {
        return false;
    }
    let new_remaining = if fuel_type == active {
        if remaining <= REFILL_THRESHOLD {
            remaining.saturating_add(burn)
        } else if fuel_type == FUEL_NORMAL && remaining < NORMAL_MAX_BURN {
            NORMAL_MAX_BURN.min(remaining.saturating_add(burn))
        } else {
            return false;
        }
    } else {
        burn
    };
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_fuel(entity, fuel_type, new_remaining);
    }
    level.send_block_entity_updated(pos);
    if !creative {
        let remainder = crafting_remainder(held);
        held.shrink(1);
        if held.is_empty() {
            if let Some(remainder) = remainder {
                *held = remainder;
            }
        } else if let Some(remainder) = remainder {
            crate::block::drops::pop_resource(level, pos, remainder);
        }
    }
    true
}
