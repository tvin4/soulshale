//! Create's simple kinetic block entities (`create:simple_kinetic`: shafts, cogwheels, ...)
//! simulated in Soulshale's own Rust world.
//!
//! The dynamic block entity keeps Create's saved kinetic fields verbatim in its data:
//! `Speed` (float, RPM-like Create speed units) and `Source` (`[x, y, z]` int array of the
//! driving block, absent on a source itself). This module adds the runtime part Create
//! computes: a block with a non-zero `Speed` and no `Source` drives coaxially adjacent
//! `create:simple_kinetic` blocks (same `axis` property, connected along that axis), which
//! copy its speed and record its position in `Source`; driven blocks whose source stops or
//! disappears lose their speed. Every tick the rotation angle advances by Create's
//! `convertToAngular(speed)` = `speed * 360 / 60 / 20` degrees in `soulshale:angle`.
//!
//! This is intentionally a small subset of Create's kinetic network: no cogwheel meshing
//! ratios, stress, gearboxes, clutches or other block entity types yet.

use soulshale_base::BlockPos;
use soulshale_data::block::BlockState;
use soulshale_nbt::{Compound, Tag};

use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// The Create block entity type whose blocks run this ticker.
pub const SIMPLE_KINETIC: &str = "create:simple_kinetic";
/// Create's saved speed field (float).
pub const SPEED_KEY: &str = "Speed";
/// Create's saved source block position (int array `[x, y, z]`).
pub const SOURCE_KEY: &str = "Source";
/// Rotation angle in degrees maintained by this module (not a Create field; Create derives it
/// from the game time for rendering).
pub const ANGLE_KEY: &str = "soulshale:angle";
/// Create's `KineticBlockEntity.convertToAngular`: `speed * 360 / 60 / 20`.
const ANGULAR_PER_SPEED: f32 = 360.0 / 60.0 / 20.0;

/// Whether block entity type `kind` is Create's `create:simple_kinetic`.
pub fn is_simple_kinetic_kind(kind: u16) -> bool {
    soulshale_data::dynamic::block_entity_name(kind) == Some(SIMPLE_KINETIC)
}

/// Initializes a freshly created kinetic block entity with Create's default `Speed` field.
pub fn seed(entity: &mut DynamicBlockEntity) {
    if is_simple_kinetic_kind(entity.kind) && entity.data.get(SPEED_KEY).is_none() {
        entity.data.insert(SPEED_KEY, Tag::Float(0.0));
    }
}

/// `Speed` of a kinetic block entity's data, accepting float/int tags.
pub fn speed_of(data: &Compound) -> f32 {
    match data.get(SPEED_KEY) {
        Some(Tag::Float(v)) => *v,
        Some(Tag::Double(v)) => *v as f32,
        Some(Tag::Int(v)) => *v as f32,
        _ => 0.0,
    }
}

/// `Source` of a kinetic block entity's data as a block position (`[x, y, z]` int array, or
/// `{X, Y, Z}` like `NbtUtils.readBlockPos` accepts).
fn source_of(data: &Compound) -> Option<BlockPos> {
    match data.get(SOURCE_KEY) {
        Some(Tag::IntArray(v)) if v.len() == 3 => Some(BlockPos::new(v[0], v[1], v[2])),
        Some(Tag::Compound(c)) => {
            let int = |key: &str| match c.get(key) {
                Some(Tag::Int(v)) => Some(*v),
                _ => None,
            };
            Some(BlockPos::new(int("X")?, int("Y")?, int("Z")?))
        }
        _ => None,
    }
}

fn float_of(data: &Compound, key: &str) -> Option<f32> {
    match data.get(key) {
        Some(Tag::Float(v)) => Some(*v),
        Some(Tag::Double(v)) => Some(*v as f32),
        _ => None,
    }
}

/// The unit offset along a block state's `axis` property.
fn axis_delta(axis: &str) -> Option<(i32, i32, i32)> {
    match axis {
        "x" => Some((1, 0, 0)),
        "y" => Some((0, 1, 0)),
        "z" => Some((0, 0, 1)),
        _ => None,
    }
}

/// Whether the block at `pos` is a dynamic `create:simple_kinetic` block with `axis`.
fn kinetic_at(level: &Level, pos: BlockPos, axis: &str) -> bool {
    if !level.is_loaded(pos) {
        return false;
    }
    let state = level.block(pos);
    if state.value_by_name("axis") != Some(axis) {
        return false;
    }
    let block = state.block();
    if soulshale_data::dynamic::block_info(block.0).is_none() {
        return false;
    }
    matches!(
        level.block_entity(pos),
        Some(BlockEntity::Dynamic(entity)) if is_simple_kinetic_kind(entity.kind)
    )
}

/// The `BlockEntityTicker` of `create:simple_kinetic` dynamic block entities: propagates speed
/// along the axis and advances the rotation angle and generic tick counter.
pub fn tick(level: &mut Level, pos: BlockPos, state: BlockState) {
    let (mut speed, source, axis) = {
        let Some(BlockEntity::Dynamic(own)) = level.block_entity(pos) else {
            return;
        };
        if !is_simple_kinetic_kind(own.kind) {
            return;
        }
        (
            speed_of(&own.data),
            source_of(&own.data),
            state.value_by_name("axis"),
        )
    };
    let driver_pos = source.filter(|&s| s != pos);

    // A driven block follows the speed of the block named by `Source`; when that source is
    // gone or stopped, it becomes an unpowered block again.
    if let Some(driver) = driver_pos {
        let driver_speed = if level.is_loaded(driver) {
            match level.block_entity(driver) {
                Some(BlockEntity::Dynamic(entity)) if is_simple_kinetic_kind(entity.kind) => {
                    speed_of(&entity.data)
                }
                _ => 0.0,
            }
        } else {
            0.0
        };
        if driver_speed == 0.0 {
            speed = 0.0;
            if let Some(BlockEntity::Dynamic(own)) = level.block_entity_mut(pos) {
                own.data.insert(SPEED_KEY, Tag::Float(0.0));
                own.data.remove(SOURCE_KEY);
            }
        } else if (driver_speed - speed).abs() > f32::EPSILON {
            speed = driver_speed;
            if let Some(BlockEntity::Dynamic(own)) = level.block_entity_mut(pos) {
                own.data.insert(SPEED_KEY, Tag::Float(speed));
            }
        }
    }

    // A block without an external source drives the idle kinetic blocks connected along the
    // same axis; blocks already driven by this one follow its current speed.
    if driver_pos.is_none()
        && let Some(axis) = axis
        && let Some((dx, dy, dz)) = axis_delta(axis)
    {
        for sign in [1, -1] {
            let neighbor = BlockPos::new(pos.x + dx * sign, pos.y + dy * sign, pos.z + dz * sign);
            if !kinetic_at(level, neighbor, axis) {
                continue;
            }
            let (adopt, neighbor_speed) = match level.block_entity(neighbor) {
                Some(BlockEntity::Dynamic(entity)) => {
                    let neighbor_source = source_of(&entity.data);
                    let neighbor_speed = speed_of(&entity.data);
                    let adopt = match neighbor_source {
                        // Idle or already driven by this block.
                        None => neighbor_speed == 0.0,
                        Some(origin) if origin == neighbor => false,
                        Some(origin) => origin == pos,
                    };
                    (adopt, neighbor_speed)
                }
                _ => (false, 0.0),
            };
            if !adopt {
                continue;
            }
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(neighbor) {
                if speed == 0.0 {
                    if neighbor_speed != 0.0 || source_of(&entity.data).is_some() {
                        entity.data.insert(SPEED_KEY, Tag::Float(0.0));
                        entity.data.remove(SOURCE_KEY);
                    }
                } else if (neighbor_speed - speed).abs() > f32::EPSILON
                    || source_of(&entity.data) != Some(pos)
                {
                    entity.data.insert(SPEED_KEY, Tag::Float(speed));
                    entity.data.insert(SOURCE_KEY, Tag::IntArray(vec![pos.x, pos.y, pos.z]));
                }
            }
        }
    }

    if let Some(BlockEntity::Dynamic(own)) = level.block_entity_mut(pos) {
        let angle = float_of(&own.data, ANGLE_KEY).unwrap_or(0.0);
        let next = (angle + speed * ANGULAR_PER_SPEED).rem_euclid(360.0);
        own.data.insert(ANGLE_KEY, Tag::Float(next));
        own.ticks = own.ticks.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_source_and_angle_helpers() {
        let mut data = Compound::new();
        assert_eq!(speed_of(&data), 0.0);
        data.insert(SPEED_KEY, Tag::Float(16.0));
        assert_eq!(speed_of(&data), 16.0);
        assert_eq!(source_of(&data), None);
        data.insert(SOURCE_KEY, Tag::IntArray(vec![5, 100, 7]));
        assert_eq!(source_of(&data), Some(BlockPos::new(5, 100, 7)));
        assert!((16.0_f32 * ANGULAR_PER_SPEED - 4.8).abs() < 1e-5);
        assert_eq!(axis_delta("x"), Some((1, 0, 0)));
        assert_eq!(axis_delta("y"), Some((0, 1, 0)));
        assert_eq!(axis_delta("z"), Some((0, 0, 1)));
        assert_eq!(axis_delta("diagonal"), None);
    }
}
