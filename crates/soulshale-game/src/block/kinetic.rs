//! Create's kinetic block entities in Soulshale's own Rust world: `create:simple_kinetic`
//! (shafts, cogwheels, large cogwheels) and `create:motor` (creative motor).
//!
//! The dynamic block entity keeps Create's saved kinetic fields verbatim in its data:
//! `Speed` (float, Create's RPM-like speed units), `Source` (`[x, y, z]` int array of the
//! driving source block, absent on a source), `ScrollValue` (int on the creative motor, default
//! 16) and, on the motor, writes its generated speed into `Speed`. Runtime fields this module
//! adds are `soulshale:angle` (rotation angle in degrees) and `soulshale:net_tick` (the source's
//! tick counter when the network last reached the block, so a disconnected or stopped network
//! clears within two ticks).
//!
//! Every tick a driving block (a creative motor, or a `simple_kinetic` block with a non-zero
//! `Speed` and no `Source`) traverses its connected kinetic component with the connection and
//! speed-modifier rules taken from Create's `RotationPropagator` for shafts and cogwheels:
//! aligned shafts/cogs transmit speed unchanged, two small cogwheels adjacent sideways mesh
//! with -1 (opposite rotation), a large cogwheel meshing with a small one gives -2 / -0.5,
//! and two meshing large cogwheels with perpendicular axes get Create's sign modifier. All
//! reached blocks store `Speed = source_speed * ratio`, `Source = source position` and the
//! rotation angle advances by Create's `convertToAngular(speed) = speed * 360 / 60 / 20`.
//!
//! Not implemented yet: water wheels and their water-flow scoring, gearboxes, clutches,
//! gearshifts, speed controllers, chain drives, stress/overstress, and block entities other
//! than `create:simple_kinetic` and `create:motor`.

use std::collections::VecDeque;

use soulshale_base::hash::FxHashSet;
use soulshale_base::BlockPos;
use soulshale_data::block::BlockState;
use soulshale_nbt::{Compound, Tag};

use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's simple kinetic block entity type (`create:shaft`, `create:cogwheel`,
/// `create:large_cogwheel`).
pub const SIMPLE_KINETIC: &str = "create:simple_kinetic";
/// Create's creative motor block entity type.
pub const MOTOR: &str = "create:motor";
/// Create's saved speed field (float).
pub const SPEED_KEY: &str = "Speed";
/// Create's saved source block position (int array `[x, y, z]`).
pub const SOURCE_KEY: &str = "Source";
/// Create's creative motor scroll value (int, default 16).
pub const SCROLL_VALUE_KEY: &str = "ScrollValue";
/// Rotation angle in degrees maintained by this module (not a Create field; Create derives it
/// from the game time for rendering).
pub const ANGLE_KEY: &str = "soulshale:angle";
/// The source's tick counter when the network last propagated to this block.
pub const NET_TICK_KEY: &str = "soulshale:net_tick";
/// Create's `KineticBlockEntity.convertToAngular`: `speed * 360 / 60 / 20`.
const ANGULAR_PER_SPEED: f32 = 360.0 / 60.0 / 20.0;
/// Ticks a driven block may miss a propagation from its source before it clears itself.
const NET_STALE_TICKS: u64 = 2;

/// The blocks this module simulates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KineticBlock {
    Shaft,
    SmallCog,
    LargeCog,
    Motor,
}

/// Whether block entity type `kind` runs this module's ticker.
pub fn is_kinetic_kind(kind: u16) -> bool {
    matches!(
        soulshale_data::dynamic::block_entity_name(kind),
        Some(SIMPLE_KINETIC | MOTOR)
    )
}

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

/// `Speed` of a kinetic block entity's data, accepting float/double/int tags.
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

fn int_of(data: &Compound, key: &str, default: i64) -> i64 {
    match data.get(key) {
        Some(Tag::Int(v)) => i64::from(*v),
        Some(Tag::Short(v)) => i64::from(*v),
        Some(Tag::Byte(v)) => i64::from(*v),
        Some(Tag::Long(v)) => *v,
        _ => default,
    }
}

/// Classifies a block state into the kinetic blocks this module simulates.
fn kinetic_block(state: BlockState) -> Option<KineticBlock> {
    let block = state.block();
    if soulshale_data::dynamic::block_info(block.0).is_none() {
        return None;
    }
    match block.name() {
        "create:shaft" => Some(KineticBlock::Shaft),
        "create:cogwheel" => Some(KineticBlock::SmallCog),
        "create:large_cogwheel" => Some(KineticBlock::LargeCog),
        "create:creative_motor" => Some(KineticBlock::Motor),
        _ => None,
    }
}

/// The block entity type name a kinetic block gets (to check that the block at a position is
/// actually a live block entity of the right kind).
fn expected_block_entity(block: KineticBlock) -> &'static str {
    match block {
        KineticBlock::Motor => MOTOR,
        _ => SIMPLE_KINETIC,
    }
}

type Offset = (i32, i32, i32);

const AXES: [Offset; 3] = [(1, 0, 0), (0, 1, 0), (0, 0, 1)];

fn axis_index(d: Offset) -> usize {
    if d.0 != 0 {
        0
    } else if d.1 != 0 {
        1
    } else {
        2
    }
}

fn choose(d: Offset, axis: usize) -> i32 {
    match axis {
        0 => d.0,
        1 => d.1,
        _ => d.2,
    }
}

fn axis_of_string(value: &str) -> Option<usize> {
    match value {
        "x" => Some(0),
        "y" => Some(1),
        "z" => Some(2),
        _ => None,
    }
}

fn facing_of(state: BlockState) -> Option<Offset> {
    match state.value_by_name("facing")? {
        "down" => Some((0, -1, 0)),
        "up" => Some((0, 1, 0)),
        "north" => Some((0, 0, -1)),
        "south" => Some((0, 0, 1)),
        "west" => Some((-1, 0, 0)),
        "east" => Some((1, 0, 0)),
        _ => None,
    }
}

/// `IRotate.getRotationAxis` for the simulated blocks.
fn rotation_axis(block: KineticBlock, state: BlockState) -> Option<usize> {
    match block {
        KineticBlock::Motor => {
            let facing = facing_of(state)?;
            Some(axis_index(facing))
        }
        _ => axis_of_string(state.value_by_name("axis")?),
    }
}

/// `IRotate.hasShaftTowards` for the simulated blocks (shafts and cogs connect along their
/// axis both ways, the creative motor only towards its `facing`).
fn has_shaft_towards(block: KineticBlock, state: BlockState, dir: Offset) -> bool {
    match block {
        KineticBlock::Motor => facing_of(state) == Some(dir),
        _ => rotation_axis(block, state) == Some(axis_index(dir)),
    }
}

/// `Direction.getNearest` (dominant axis, ties resolved like the axis order).
fn nearest_dir(d: Offset) -> Offset {
    let (ax, ay, az) = (d.0.abs(), d.1.abs(), d.2.abs());
    if ax >= ay && ax >= az {
        (d.0.signum(), 0, 0)
    } else if ay >= az {
        (0, d.1.signum(), 0)
    } else {
        (0, 0, d.2.signum())
    }
}

/// `RotationPropagator.getRotationSpeedModifier` restricted to shafts, small/large cogwheels
/// and the creative motor (Create 6.0.10 rules; no speed controllers, gearboxes, chain drives).
fn speed_modifier(
    from_block: KineticBlock,
    from_state: BlockState,
    to_block: KineticBlock,
    to_state: BlockState,
    d: Offset,
) -> f32 {
    let near = nearest_dir(d);
    let near_axis = axis_index(near);
    // `aligned`: d only along the nearest direction's axis and a shaft end towards the other.
    let mut aligned = true;
    for (axis, _) in AXES.iter().enumerate() {
        if axis != near_axis && choose(d, axis) != 0 {
            aligned = false;
        }
    }
    if aligned
        && has_shaft_towards(from_block, from_state, near)
        && has_shaft_towards(to_block, to_state, (-near.0, -near.1, -near.2))
    {
        return 1.0;
    }
    let from_axis = rotation_axis(from_block, from_state);
    let to_axis = rotation_axis(to_block, to_state);
    let (Some(from_axis), Some(to_axis)) = (from_axis, to_axis) else {
        return 0.0;
    };
    let both_small = from_block == KineticBlock::SmallCog && to_block == KineticBlock::SmallCog;
    if both_small {
        // Two small cogs with the same axis adjacent sideways mesh with opposite rotation.
        if d.0.abs() + d.1.abs() + d.2.abs() == 1
            && to_block != KineticBlock::LargeCog
            && near_axis != from_axis
            && from_axis == to_axis
        {
            return -1.0;
        }
        return 0.0;
    }
    let both_large = from_block == KineticBlock::LargeCog && to_block == KineticBlock::LargeCog;
    if both_large {
        // Create's `isLargeToLargeGear`: axes differ, d only along the third axis.
        if from_axis != to_axis {
            let mut valid = true;
            for (axis, _) in AXES.iter().enumerate() {
                let value = choose(d, axis);
                if axis == from_axis || axis == to_axis {
                    if value != 0 {
                        valid = false;
                    }
                } else if value == 0 {
                    valid = false;
                }
            }
            if valid {
                let sign_a = choose(d, from_axis) > 0;
                let sign_b = choose(d, to_axis) > 0;
                return if sign_a ^ sign_b { -1.0 } else { 1.0 };
            }
        }
        return 0.0;
    }
    // Create's `isLargeToSmallCog`: same axis, no offset along it, diagonal by one in the
    // other two axes.
    let large_to_small = |large_axis: usize, small_axis: usize| -> bool {
        if large_axis != small_axis || choose(d, large_axis) != 0 {
            return false;
        }
        for (axis, _) in AXES.iter().enumerate() {
            if axis != large_axis && choose(d, axis).abs() != 1 {
                return false;
            }
        }
        true
    };
    if from_block == KineticBlock::LargeCog
        && to_block == KineticBlock::SmallCog
        && large_to_small(from_axis, to_axis)
    {
        return -2.0;
    }
    if from_block == KineticBlock::SmallCog
        && to_block == KineticBlock::LargeCog
        && large_to_small(to_axis, from_axis)
    {
        return -0.5;
    }
    0.0
}

/// The 18 neighbour offsets Create considers for shafts and cogwheels: 6 axis directions and
/// the 12 edge diagonals (squared distance 2, used for large cogwheel meshing).
const NEIGHBOUR_OFFSETS: [Offset; 18] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
    (1, 1, 0),
    (1, -1, 0),
    (-1, 1, 0),
    (-1, -1, 0),
    (1, 0, 1),
    (1, 0, -1),
    (-1, 0, 1),
    (-1, 0, -1),
    (0, 1, 1),
    (0, 1, -1),
    (0, -1, 1),
    (0, -1, -1),
];

/// The kinetic block at `pos`, with its state and live block entity type.
fn kinetic_at(level: &Level, pos: BlockPos) -> Option<(BlockState, KineticBlock)> {
    if !level.is_loaded(pos) {
        return None;
    }
    let state = level.block(pos);
    let block = kinetic_block(state)?;
    match level.block_entity(pos) {
        Some(BlockEntity::Dynamic(entity))
            if soulshale_data::dynamic::block_entity_name(entity.kind)
                == Some(expected_block_entity(block)) =>
        {
            Some((state, block))
        }
        _ => None,
    }
}

/// The generated speed of a creative motor: `convertToDirection(ScrollValue, facing)`, with
/// Create's default `ScrollValue` 16 and positive directions up/south/east.
fn motor_generated_speed(state: BlockState, data: &Compound) -> f32 {
    let scroll = int_of(data, SCROLL_VALUE_KEY, 16) as f32;
    let positive = match state.value_by_name("facing") {
        Some("up" | "south" | "east") => true,
        _ => false,
    };
    if positive { scroll } else { -scroll }
}

/// Whether a kinetic block entity at `pos` is an active source (creative motor, or a
/// `simple_kinetic` block with no external `Source` and a non-zero `Speed`).
fn is_driver(kind: u16, data: &Compound, pos: BlockPos) -> bool {
    if soulshale_data::dynamic::block_entity_name(kind) == Some(MOTOR) {
        return true;
    }
    let source = source_of(data);
    let own = source.is_none() || source == Some(pos);
    own && speed_of(data).abs() > f32::EPSILON
}

/// What the traversal assigns to one reached block.
struct Reached {
    pos: BlockPos,
    speed: f32,
    active: bool,
}

/// Traverses the connected kinetic component of `root` and returns the blocks to update.
/// When `root_speed` is zero the reached non-driver blocks are cleared instead.
fn traverse(
    level: &Level,
    root: BlockPos,
    root_state: BlockState,
    root_block: KineticBlock,
    root_speed: f32,
) -> Vec<Reached> {
    let mut out = Vec::new();
    let mut seen = FxHashSet::default();
    seen.insert(root);
    let mut queue = VecDeque::new();
    queue.push_back((root, root_state, root_block, 1.0_f32));
    while let Some((pos, state, block, ratio)) = queue.pop_front() {
        for offset in NEIGHBOUR_OFFSETS {
            let neighbor = BlockPos::new(pos.x + offset.0, pos.y + offset.1, pos.z + offset.2);
            if seen.contains(&neighbor) {
                continue;
            }
            let Some((neighbor_state, neighbor_block)) = kinetic_at(level, neighbor) else {
                continue;
            };
            let modifier = speed_modifier(block, state, neighbor_block, neighbor_state, offset);
            if modifier == 0.0 {
                continue;
            }
            // Another active driver (motor or self-driven block) keeps its own network.
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity(neighbor)
                && is_driver(entity.kind, &entity.data, neighbor)
            {
                seen.insert(neighbor);
                continue;
            }
            seen.insert(neighbor);
            let next_ratio = ratio * modifier;
            if root_speed == 0.0 {
                out.push(Reached {
                    pos: neighbor,
                    speed: 0.0,
                    active: false,
                });
            } else {
                out.push(Reached {
                    pos: neighbor,
                    speed: root_speed * next_ratio,
                    active: true,
                });
                queue.push_back((neighbor, neighbor_state, neighbor_block, next_ratio));
            }
        }
    }
    out
}

/// Applies one tick of kinetic network propagation and rotation for a kinetic block entity.
pub fn tick(level: &mut Level, pos: BlockPos, state: BlockState) {
    let Some(block) = kinetic_block(state) else {
        return;
    };
    let Some(BlockEntity::Dynamic(own)) = level.block_entity(pos) else {
        return;
    };
    let kind = own.kind;
    let source = source_of(&own.data);
    let is_motor = soulshale_data::dynamic::block_entity_name(kind) == Some(MOTOR);
    let own_ticks = own.ticks;

    if is_motor {
        // A creative motor is always its own source; its speed comes from ScrollValue/facing.
        let generated = motor_generated_speed(state, &own.data);
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            entity.data.insert(SPEED_KEY, Tag::Float(generated));
            entity.data.remove(SOURCE_KEY);
            entity
                .data
                .insert(NET_TICK_KEY, Tag::Long(i64::try_from(own_ticks).unwrap_or(i64::MAX)));
        }
        let reached = traverse(level, pos, state, block, generated);
        apply(level, reached, pos, generated, own_ticks);
    } else if source.is_none() || source == Some(pos) {
        // A `simple_kinetic` block without an external source drives its own network when its
        // Speed is non-zero. An idle block (Speed 0) does not clear its neighbours: driven
        // blocks stop on their own once their source's Speed is 0 or their net marker is stale.
        let speed = speed_of(&own.data);
        if source == Some(pos) {
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
                entity.data.remove(SOURCE_KEY);
            }
        }
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            entity
                .data
                .insert(NET_TICK_KEY, Tag::Long(i64::try_from(own_ticks).unwrap_or(i64::MAX)));
        }
        if speed.abs() > f32::EPSILON {
            let reached = traverse(level, pos, state, block, speed);
            apply(level, reached, pos, speed, own_ticks);
        }
    } else if let Some(root) = source {
        // A driven block stays driven only while its source is an active kinetic source that
        // propagated to it recently (a broken connection stops updating the tick marker).
        let net_tick = int_of(&own.data, NET_TICK_KEY, -1);
        let root_speed = kinetic_at(level, root)
            .and_then(|(root_state, root_block)| {
                let Some(BlockEntity::Dynamic(root_entity)) = level.block_entity(root) else {
                    return None;
                };
                let speed = if root_block == KineticBlock::Motor {
                    motor_generated_speed(root_state, &root_entity.data)
                } else {
                    speed_of(&root_entity.data)
                };
                let fresh = net_tick >= 0
                    && i64::try_from(root_entity.ticks).ok().is_some_and(|ticks| {
                        ticks >= net_tick && ticks - net_tick <= NET_STALE_TICKS as i64
                    });
                (speed.abs() > f32::EPSILON && fresh).then_some(speed)
            });
        if root_speed.is_none() {
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
                entity.data.insert(SPEED_KEY, Tag::Float(0.0));
                entity.data.remove(SOURCE_KEY);
                entity.data.remove(NET_TICK_KEY);
            }
        }
    }

    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        let speed = speed_of(&entity.data);
        let angle = float_of(&entity.data, ANGLE_KEY).unwrap_or(0.0);
        let next = (angle + speed * ANGULAR_PER_SPEED).rem_euclid(360.0);
        entity.data.insert(ANGLE_KEY, Tag::Float(next));
        entity.ticks = entity.ticks.wrapping_add(1);
    }
}

/// Writes the traversal's speeds and sources into the reached block entities.
fn apply(
    level: &mut Level,
    reached: Vec<Reached>,
    root: BlockPos,
    root_speed: f32,
    root_ticks: u64,
) {
    let source_tag = Tag::IntArray(vec![root.x, root.y, root.z]);
    let net_tick = Tag::Long(i64::try_from(root_ticks).unwrap_or(i64::MAX));
    for update in reached {
        let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(update.pos) else {
            continue;
        };
        if update.active {
            let current = speed_of(&entity.data);
            if (current - update.speed).abs() > f32::EPSILON {
                entity.data.insert(SPEED_KEY, Tag::Float(update.speed));
            }
            if source_of(&entity.data) != Some(root) {
                entity.data.insert(SOURCE_KEY, source_tag.clone());
            }
            entity.data.insert(NET_TICK_KEY, net_tick.clone());
        } else if root_speed == 0.0 {
            entity.data.insert(SPEED_KEY, Tag::Float(0.0));
            entity.data.remove(SOURCE_KEY);
            entity.data.remove(NET_TICK_KEY);
        }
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
        assert_eq!(axis_of_string("x"), Some(0));
        assert_eq!(axis_of_string("y"), Some(1));
        assert_eq!(axis_of_string("z"), Some(2));
        assert_eq!(axis_of_string("diagonal"), None);
    }
}
