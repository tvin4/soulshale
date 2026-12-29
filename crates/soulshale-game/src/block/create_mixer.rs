//! Create's mechanical mixer in Soulshale's own Rust world: `create:mechanical_mixer`
//! (`create:mechanical_mixer` block entity).
//!
//! The mixer is a vertical kinetic block (rotation axis Y) that, like Create's
//! `MechanicalMixerBlock` (an `ICogWheel`), meshes as a small cogwheel with adjacent
//! cogwheels, requires Create's MEDIUM speed level (`|speed| >= 20`) and works over a basin two
//! blocks below (one block of air between). Its block entity stores Create's fields `Running`
//! (boolean) and `Ticks` (`runningTicks`, 0..40) next to the kinetic `Speed`/`Source`.
//!
//! While running it counts `runningTicks` to 20 (extended head position), then holds at 20 for
//! `processingTicks` while the whisk spins and finally applies the basin's `create:mixing`
//! recipe (`MechanicalMixerBlockEntity.tick`): the starting processing time is
//! `max(1, 1 + log2((int)(512 / |speed|)) * ceil(processing_time / 100 * 15))` and counts down
//! one per tick. After applying, the same recipe continues immediately when the basin still
//! matches it (`continueWithPreviousRecipe`); otherwise the head retracts to 40 ticks and the
//! next recipe starts. `processingTicks` is a runtime field kept under the server-only
//! `soulshale:mixer_processing` key (stripped from block entity updates like the other
//! `soulshale:*` fields). A basin without a `create:mixing` recipe falls back to shapeless
//! crafting recipes with more than one ingredient (Create's `allowShapelessInMixer`, skipping
//! `_manual_only` recipes and square recipes the press compresses, `find_basin_shapeless`):
//! `mixing_ticks` uses Create's default duration 100 for them and applying consumes one item
//! per ingredient, inserts the result and crafting remainders into the basin's output
//! inventory. Recipes with fluid or heat requirements never match (the native basin has neither
//! fluids nor a blaze burner yet).

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_nbt::Tag;

use crate::block::create_press::{apply_mixing_on_basin, basin_mixing_entry, is_basin};
use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's mechanical mixer block entity type.
pub const MIXER: &str = "create:mechanical_mixer";

/// The mixer's saved `MechanicalMixerBlockEntity` fields.
pub const RUNNING_KEY: &str = "Running";
pub const TICKS_KEY: &str = "Ticks";
/// Runtime-only processing timer (`processingTicks`; not saved by Create, kept server-side).
pub const PROCESSING_KEY: &str = "soulshale:mixer_processing";

/// `runningTicks` at which the whisk is fully lowered and processing runs, and where the cycle
/// resets.
const EXTENDED_TICKS: i32 = 20;
const RESET_TICKS: i32 = 40;
/// `MechanicalMixerBlock.getMinimumRequiredSpeedLevel()` = `IRotate.SpeedLevel.MEDIUM` (20).
const MIN_SPEED: f32 = 20.0;

/// Whether `block` is Create's mechanical mixer.
#[inline]
pub fn is_mixer(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == MIXER)
}

/// Initializes a freshly created mixer block entity with Create's default
/// `MechanicalMixerBlockEntity` state (`Speed` is seeded by [`kinetic::seed`]).
pub fn seed(entity: &mut DynamicBlockEntity) {
    if soulshale_data::dynamic::block_entity_name(entity.kind) != Some(MIXER) {
        return;
    }
    if entity.data.get(RUNNING_KEY).is_none() {
        entity.data.insert(RUNNING_KEY, Tag::Byte(0));
    }
    if entity.data.get(TICKS_KEY).is_none() {
        entity.data.insert(TICKS_KEY, Tag::Int(0));
    }
    if entity.data.get(PROCESSING_KEY).is_none() {
        entity.data.insert(PROCESSING_KEY, Tag::Int(-1));
    }
}

fn int_of(data: &soulshale_nbt::Compound, key: &str, default: i32) -> i32 {
    match data.get(key) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Byte(v)) => i32::from(*v),
        _ => default,
    }
}

fn bool_of(data: &soulshale_nbt::Compound, key: &str) -> bool {
    match data.get(key) {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        _ => false,
    }
}

/// `Mth.log2(int)`: floor of the base-2 logarithm of a positive integer, 0 otherwise.
fn log2_int(value: i32) -> i32 {
    if value <= 0 {
        0
    } else {
        31 - i32::try_from(value.leading_zeros()).unwrap_or(31)
    }
}

/// The initial `processingTicks` of a mixer cycle (`MechanicalMixerBlockEntity.tick`):
/// `max(1, 1 + log2((int)(512 / |speed|)) * ceil(processing_factor * 15))`.
fn mixing_ticks(speed_abs: f32, processing_factor: f32) -> i32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java's float to int cast truncates"
    )]
    let ratio = (512.0_f32 / speed_abs) as i32;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java's float to int cast after Mth.ceil"
    )]
    let factor = (processing_factor * 15.0_f32).ceil() as i32;
    (1 + log2_int(ratio) * factor).max(1)
}

fn write_mixer(entity: &mut DynamicBlockEntity, running: bool, ticks: i32, processing_ticks: i32) {
    entity
        .data
        .insert(RUNNING_KEY, Tag::Byte(i8::from(running)));
    entity.data.insert(TICKS_KEY, Tag::Int(ticks));
    entity
        .data
        .insert(PROCESSING_KEY, Tag::Int(processing_ticks));
}

/// One tick of the mechanical mixer (`MechanicalMixerBlockEntity.tick`), called after the
/// kinetic network update of the mixer.
pub fn tick_mixer(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_mixer(state.block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    let speed = kinetic::speed_of(&entity.data);
    let overstressed = matches!(
        entity.data.get(kinetic::OVERSTRESSED_KEY),
        Some(Tag::Byte(value)) if *value != 0
    );
    let speed_abs = if overstressed { 0.0 } else { speed.abs() };
    let mut running = bool_of(&entity.data, RUNNING_KEY);
    let mut ticks = int_of(&entity.data, TICKS_KEY, 0);
    let mut processing_ticks = int_of(&entity.data, PROCESSING_KEY, -1);
    let basin_pos = BlockPos::new(pos.x, pos.y - 2, pos.z);
    let mut notify = false;

    if ticks >= RESET_TICKS {
        // The head fully retracted: the cycle is over and the basin is checked afresh.
        running = false;
        ticks = 0;
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            write_mixer(entity, running, ticks, processing_ticks);
        }
        level.send_block_entity_updated(pos);
        return;
    }
    if running && !is_basin(level.block(basin_pos).block()) {
        // `onBasinRemoved`: stop the cycle without applying anything.
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            write_mixer(entity, false, 0, -1);
        }
        level.send_block_entity_updated(pos);
        return;
    }

    if running {
        if speed_abs == 0.0 || speed_abs < MIN_SPEED {
            // `isSpeedRequirementFulfilled` fails: the head retracts instead of processing.
            if ticks < EXTENDED_TICKS {
                ticks = RESET_TICKS - ticks;
            } else if ticks == EXTENDED_TICKS {
                ticks += 1;
            }
        } else if ticks == EXTENDED_TICKS {
            if processing_ticks < 0 {
                let duration = basin_mixing_entry(level, basin_pos).map_or(100, |(_, time)| time);
                let factor = if duration != 0 {
                    duration as f32 / 100.0
                } else {
                    1.0
                };
                processing_ticks = mixing_ticks(speed_abs, factor);
            } else {
                processing_ticks -= 1;
                if processing_ticks == 0 {
                    let before = basin_mixing_entry(level, basin_pos).map(|(id, _)| id);
                    ticks += 1;
                    processing_ticks = -1;
                    let applied = apply_mixing_on_basin(level, basin_pos);
                    if applied.is_some() {
                        let after = basin_mixing_entry(level, basin_pos).map(|(id, _)| id);
                        if before.is_some() && before == after {
                            // `continueWithPreviousRecipe`: start the next cycle at once.
                            ticks = EXTENDED_TICKS;
                        }
                    }
                    notify = true;
                }
            }
        }
        if ticks != EXTENDED_TICKS {
            ticks += 1;
        }
    } else if speed_abs >= MIN_SPEED && basin_mixing_entry(level, basin_pos).is_some() {
        // `updateBasin` -> `startProcessingBasin`: whisk lowers; processing starts at tick 20.
        running = true;
        ticks = 0;
        processing_ticks = -1;
        notify = true;
    }

    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_mixer(entity, running, ticks, processing_ticks);
    }
    if notify {
        level.send_block_entity_updated(pos);
    }
}
