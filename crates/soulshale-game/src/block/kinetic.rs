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
//! Also simulated: `create:clutch` and `create:gearshift` (`SplitShaftBlockEntity`: along-axis
//! shafts; when `powered`, the clutch blocks rotation past its input side and the gearshift
//! inverts it, following Create's `RotationPropagator.getAxisModifier` / `SplitShaftBlockEntity`
//! rules, and their `powered` state tracks `Level.hasNeighborSignal` each tick), and
//! `create:gearbox` (shafts on the four faces perpendicular to its `axis`; Create's gearbox
//! axis-sign rules for the rotation it conveys to each side).
//!
//! Not implemented yet: rotation speed controllers, chain drives, sequenced gearshifts and
//! other kinetic block entities beyond the ones listed above.

use std::collections::VecDeque;

use soulshale_base::BlockPos;
use soulshale_base::hash::FxHashSet;
use soulshale_data::block::BlockState;
use soulshale_nbt::{Compound, Tag};

use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's simple kinetic block entity type (`create:shaft`, `create:cogwheel`,
/// `create:large_cogwheel`).
pub const SIMPLE_KINETIC: &str = "create:simple_kinetic";
/// Create's creative motor block entity type.
pub const MOTOR: &str = "create:motor";
/// Create's small water wheel block entity type (`create:water_wheel`).
pub const WATER_WHEEL: &str = "create:water_wheel";
/// Create's large water wheel block entity type (`create:large_water_wheel`).
pub const LARGE_WATER_WHEEL: &str = "create:large_water_wheel";
/// Create's saved speed field (float).
pub const SPEED_KEY: &str = "Speed";
/// Create's saved source block position (int array `[x, y, z]`).
pub const SOURCE_KEY: &str = "Source";
/// Create's creative motor scroll value (int, default 16).
pub const SCROLL_VALUE_KEY: &str = "ScrollValue";
/// Create's water wheel flow score (int, -1..=1 times the hitting streams).
pub const FLOW_SCORE_KEY: &str = "FlowScore";
/// Rotation angle in degrees maintained by this module (not a Create field; Create derives it
/// from the game time for rendering).
pub const ANGLE_KEY: &str = "soulshale:angle";
/// The source's tick counter when the network last propagated to this block.
pub const NET_TICK_KEY: &str = "soulshale:net_tick";
/// Total network stress (`Σ impact × |speed|`) in Create stress units.
pub const STRESS_KEY: &str = "soulshale:stress";
/// Total network capacity (`Σ capacity × |source speed|`) in Create stress units.
pub const CAPACITY_KEY: &str = "soulshale:capacity";
/// `1` when the kinetic network is overstressed (stress > capacity), else `0`.
pub const OVERSTRESSED_KEY: &str = "soulshale:overstressed";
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
    WaterWheel,
    LargeWaterWheel,
    Millstone,
    Press,
    CrushingWheel,
    Mixer,
    Deployer,
    Saw,
    Fan,
    Clutch,
    Gearshift,
    Gearbox,
}

/// The block entity type name of Create's millstone (kept here for the shared name table).
pub const MILLSTONE: &str = crate::block::create_machine::MILLSTONE;
/// The block entity type name of Create's mechanical press.
pub const PRESS: &str = crate::block::create_press::PRESS;
/// The block entity type name of Create's crushing wheel.
pub const CRUSHING_WHEEL: &str = crate::block::create_crusher::WHEEL;
/// The block entity type name of Create's mechanical mixer.
pub const MIXER: &str = crate::block::create_mixer::MIXER;
/// The block entity type name of Create's deployer.
pub const DEPLOYER: &str = crate::block::create_deployer::DEPLOYER;
/// The block entity type name of Create's mechanical saw.
pub const SAW: &str = crate::block::create_saw::SAW_BE;
/// The block entity type name of Create's encased fan.
pub const FAN: &str = crate::block::create_fan::FAN_BE;
/// The block entity type name of Create's clutch.
pub const CLUTCH: &str = "create:clutch";
/// The block entity type name of Create's gearshift.
pub const GEARSHIFT: &str = "create:gearshift";
/// The block entity type name of Create's gearbox.
pub const GEARBOX: &str = "create:gearbox";

/// Whether block entity type `kind` runs this module's ticker.
pub fn is_kinetic_kind(kind: u16) -> bool {
    matches!(
        soulshale_data::dynamic::block_entity_name(kind),
        Some(
            SIMPLE_KINETIC
                | MOTOR
                | WATER_WHEEL
                | LARGE_WATER_WHEEL
                | MILLSTONE
                | PRESS
                | CRUSHING_WHEEL
                | MIXER
                | DEPLOYER
                | SAW
                | FAN
                | CLUTCH
                | GEARSHIFT
                | GEARBOX
        )
    )
}

/// Initializes a freshly created kinetic block entity with Create's default fields.
pub fn seed(entity: &mut DynamicBlockEntity) {
    crate::block::create_press::seed(entity);
    crate::block::create_crusher::seed(entity);
    crate::block::create_mixer::seed(entity);
    crate::block::create_deployer::seed(entity);
    crate::block::create_saw::seed(entity);
    crate::block::create_fan::seed(entity);
    crate::block::create_blaze::seed(entity);
    match soulshale_data::dynamic::block_entity_name(entity.kind) {
        Some(
            SIMPLE_KINETIC | MILLSTONE | PRESS | CRUSHING_WHEEL | MIXER | DEPLOYER | SAW | FAN
            | CLUTCH | GEARSHIFT | GEARBOX,
        ) => {
            if entity.data.get(SPEED_KEY).is_none() {
                entity.data.insert(SPEED_KEY, Tag::Float(0.0));
            }
        }
        Some(MOTOR) => {
            if entity.data.get(SCROLL_VALUE_KEY).is_none() {
                entity.data.insert(SCROLL_VALUE_KEY, Tag::Int(16));
            }
        }
        Some(WATER_WHEEL | LARGE_WATER_WHEEL) => {
            if entity.data.get(SPEED_KEY).is_none() {
                entity.data.insert(SPEED_KEY, Tag::Float(0.0));
            }
            if entity.data.get(FLOW_SCORE_KEY).is_none() {
                entity.data.insert(FLOW_SCORE_KEY, Tag::Int(0));
            }
        }
        _ => {}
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
        "create:water_wheel" => Some(KineticBlock::WaterWheel),
        "create:large_water_wheel" => Some(KineticBlock::LargeWaterWheel),
        "create:millstone" => Some(KineticBlock::Millstone),
        "create:mechanical_press" => Some(KineticBlock::Press),
        "create:crushing_wheel" => Some(KineticBlock::CrushingWheel),
        "create:mechanical_mixer" => Some(KineticBlock::Mixer),
        "create:deployer" => Some(KineticBlock::Deployer),
        "create:mechanical_saw" => Some(KineticBlock::Saw),
        "create:encased_fan" => Some(KineticBlock::Fan),
        "create:clutch" => Some(KineticBlock::Clutch),
        "create:gearshift" => Some(KineticBlock::Gearshift),
        "create:gearbox" => Some(KineticBlock::Gearbox),
        _ => None,
    }
}

/// The block entity type name a kinetic block gets (to check that the block at a position is
/// actually a live block entity of the right kind).
fn expected_block_entity(block: KineticBlock) -> &'static str {
    match block {
        KineticBlock::Motor => MOTOR,
        KineticBlock::WaterWheel => WATER_WHEEL,
        KineticBlock::LargeWaterWheel => LARGE_WATER_WHEEL,
        KineticBlock::Millstone => MILLSTONE,
        KineticBlock::Press => PRESS,
        KineticBlock::CrushingWheel => CRUSHING_WHEEL,
        KineticBlock::Mixer => MIXER,
        KineticBlock::Deployer => DEPLOYER,
        KineticBlock::Saw => SAW,
        KineticBlock::Fan => FAN,
        KineticBlock::Clutch => CLUTCH,
        KineticBlock::Gearshift => GEARSHIFT,
        KineticBlock::Gearbox => GEARBOX,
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
        KineticBlock::Motor | KineticBlock::WaterWheel => {
            let facing = facing_of(state)?;
            Some(axis_index(facing))
        }
        KineticBlock::Millstone => Some(1),
        // `MechanicalPressBlock.getRotationAxis`: the horizontal facing's axis.
        KineticBlock::Press => Some(axis_index(facing_of(state)?)),
        // `MechanicalMixerBlock.getRotationAxis`: vertical.
        KineticBlock::Mixer => Some(1),
        // `DirectionalAxisKineticBlock.getRotationAxis` with `axis_along_first=true` (the
        // dropped Create property): facing X -> axis Y, facing Y/Z -> axis X.
        KineticBlock::Deployer => Some(match axis_index(facing_of(state)?) {
            0 => 1,
            _ => 0,
        }),
        // `SawBlock.getRotationAxis`: horizontal facing turns around its facing axis, a
        // vertical facing falls back to `DirectionalAxisKineticBlock` (axis_along_first=true:
        // facing Y -> axis X).
        KineticBlock::Saw => {
            let facing = facing_of(state)?;
            let axis = axis_index(facing);
            Some(if axis != 1 { axis } else { 0 })
        }
        // `EncasedFanBlock.getRotationAxis`: the facing axis.
        KineticBlock::Fan => Some(axis_index(facing_of(state)?)),
        _ => axis_of_string(state.value_by_name("axis")?),
    }
}

/// `IRotate.hasShaftTowards` for the simulated blocks (shafts and cogs connect along their
/// axis both ways, the creative motor only towards its `facing`, the millstone only towards
/// its bottom).
fn has_shaft_towards(block: KineticBlock, state: BlockState, dir: Offset) -> bool {
    match block {
        KineticBlock::Motor => facing_of(state) == Some(dir),
        KineticBlock::Millstone => dir == (0, -1, 0),
        // `MechanicalPressBlock.hasShaftTowards`: any direction along the facing's axis.
        KineticBlock::Press => facing_of(state).is_some_and(|f| axis_index(f) == axis_index(dir)),
        // `MechanicalMixerBlock.hasShaftTowards` is always false (it is an `ICogWheel`).
        KineticBlock::Mixer => false,
        // `SawBlock.hasShaftTowards`: a horizontal saw has a shaft only on its back face, a
        // vertical one on both ends of its rotation axis.
        KineticBlock::Saw => match facing_of(state) {
            Some(facing) if axis_index(facing) != 1 => dir == (-facing.0, -facing.1, -facing.2),
            _ => rotation_axis(block, state) == Some(axis_index(dir)),
        },
        // `EncasedFanBlock.hasShaftTowards`: only the back face (opposite `facing`).
        KineticBlock::Fan => {
            facing_of(state).is_some_and(|facing| dir == (-facing.0, -facing.1, -facing.2))
        }
        // `GearboxBlock.hasShaftTowards`: the four faces perpendicular to its `axis`
        // (`direction.getAxis() != state.getValue(AXIS)`).
        KineticBlock::Gearbox => rotation_axis(block, state) != Some(axis_index(dir)),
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

/// Whether a kinetic block is an `ICogWheel` small cogwheel for meshing (`create:cogwheel`
/// and Create's mechanical mixer, whose block implements `ICogWheel` as a small cog).
fn is_small_cog(block: KineticBlock) -> bool {
    matches!(block, KineticBlock::SmallCog | KineticBlock::Mixer)
}

/// Whether a boolean-like Create block state property (`powered`) is `"true"`.
fn powered_of(state: BlockState) -> bool {
    state.value_by_name("powered") == Some("true")
}

/// `Direction.AxisDirection.POSITIVE` of a unit direction (the sign of its axis component).
fn axis_positive(dir: Offset) -> bool {
    choose(dir, axis_index(dir)) > 0
}

/// Create's `RotationPropagator.getAxisModifier(be, dir)`: the transmission factor a
/// directional-shaft block contributes on `dir`. `source_facing` is the direction from the
/// block towards the neighbour it is driven from (`None` for the traversal root, which Create
/// treats as a source with factor 1).
///
/// - gearbox: `dir` on the source axis gives `1` towards the source and `-1` towards the
///   opposite side; on another axis, equal axis directions give `-1`, opposite ones `1`
///   (`GearboxBlockEntity` handling in `getAxisModifier`);
/// - clutch (`ClutchBlockEntity.getRotationSpeedModifier`): `0` on the driven-out side
///   (`dir != source_facing`) while powered, else `1`;
/// - gearshift (`GearshiftBlockEntity.getRotationSpeedModifier`): `-1` on the driven-out side
///   while powered, else `1`.
fn axis_modifier(
    block: KineticBlock,
    state: BlockState,
    dir: Offset,
    source_facing: Option<Offset>,
) -> f32 {
    let Some(source_facing) = source_facing else {
        return 1.0;
    };
    match block {
        KineticBlock::Gearbox => {
            if axis_index(dir) == axis_index(source_facing) {
                if dir == source_facing { 1.0 } else { -1.0 }
            } else if axis_positive(dir) == axis_positive(source_facing) {
                -1.0
            } else {
                1.0
            }
        }
        KineticBlock::Clutch => {
            if dir != source_facing && powered_of(state) {
                0.0
            } else {
                1.0
            }
        }
        KineticBlock::Gearshift => {
            if dir != source_facing && powered_of(state) {
                -1.0
            } else {
                1.0
            }
        }
        _ => 1.0,
    }
}

/// `RotationPropagator.getRotationSpeedModifier` restricted to shafts, small/large cogwheels,
/// the creative motor, and the clutch/gearshift/gearbox transmission blocks (Create 6.0.10
/// rules; no speed controllers or chain drives). `from_entry` is the direction from the `from`
/// block back to the neighbour it is driven from (see [`axis_modifier`]).
fn speed_modifier(
    from_block: KineticBlock,
    from_state: BlockState,
    to_block: KineticBlock,
    to_state: BlockState,
    d: Offset,
    from_entry: Option<Offset>,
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
        let back = (-near.0, -near.1, -near.2);
        let from_factor = axis_modifier(from_block, from_state, near, from_entry);
        let to_factor = axis_modifier(to_block, to_state, back, Some(back));
        if to_factor == 0.0 {
            return 0.0;
        }
        return from_factor / to_factor;
    }
    let from_axis = rotation_axis(from_block, from_state);
    let to_axis = rotation_axis(to_block, to_state);
    let (Some(from_axis), Some(to_axis)) = (from_axis, to_axis) else {
        return 0.0;
    };
    // Create's `ICogWheel.isSmallCog`: small cogwheels (and the mixer) with the same axis
    // adjacent sideways mesh with opposite rotation.
    if is_small_cog(from_block) && is_small_cog(to_block) {
        if d.0.abs() + d.1.abs() + d.2.abs() == 1 && near_axis != from_axis && from_axis == to_axis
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
        && is_small_cog(to_block)
        && large_to_small(from_axis, to_axis)
    {
        return -2.0;
    }
    if is_small_cog(from_block)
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

/// Whether a kinetic block entity at `pos` is an active source (creative motor, water wheel, or
/// a `simple_kinetic` block with no external `Source` and a non-zero `Speed`).
fn is_driver(kind: u16, data: &Compound, pos: BlockPos) -> bool {
    if matches!(
        soulshale_data::dynamic::block_entity_name(kind),
        Some(MOTOR | WATER_WHEEL | LARGE_WATER_WHEEL)
    ) {
        return true;
    }
    let source = source_of(data);
    let own = source.is_none() || source == Some(pos);
    own && speed_of(data).abs() > f32::EPSILON
}

/// Rotates a vector 90 degrees around the positive unit axis (right-handed, `axis × v`).
fn rotate_90(v: (f64, f64, f64), axis: usize) -> (f64, f64, f64) {
    match axis {
        0 => (0.0, -v.2, v.1),
        1 => (v.2, 0.0, -v.0),
        _ => (-v.1, v.0, 0.0),
    }
}

/// `WaterWheelBlockEntity.SMALL_OFFSETS` / `LARGE_OFFSETS` for one wheel axis.
fn wheel_offsets(block: KineticBlock, axis: usize) -> Vec<Offset> {
    let mut perpendicular = Vec::new();
    for (index, unit) in AXES.iter().enumerate() {
        if index != axis {
            perpendicular.push(*unit);
            perpendicular.push((-unit.0, -unit.1, -unit.2));
        }
    }
    match block {
        KineticBlock::WaterWheel => perpendicular,
        KineticBlock::LargeWaterWheel => {
            let mut out = Vec::new();
            for d in &perpendicular {
                out.push((d.0 * 2, d.1 * 2, d.2 * 2));
                for e in &perpendicular {
                    if axis_index(*e) != axis_index(*d) {
                        out.push((d.0 * 2 + e.0, d.1 * 2 + e.1, d.2 * 2 + e.2));
                    }
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

/// `WaterWheelBlockEntity.determineAndApplyFlowScore`: counts flowing fluid streams around the
/// wheel that hit one of its blades (`|dot(flow, rotated offset)| > 0.5`).
fn flow_score(level: &Level, pos: BlockPos, state: BlockState, block: KineticBlock) -> i32 {
    let Some(axis) = rotation_axis(block, state) else {
        return 0;
    };
    let unit = AXES[axis];
    // The flow component along the wheel's axis does not turn it.
    let mask = (
        1.0 - f64::from(unit.0),
        1.0 - f64::from(unit.1),
        1.0 - f64::from(unit.2),
    );
    let facts = crate::contact_blocks::fluid_facts();
    let water_id = soulshale_data::registry::FLUID.id(soulshale_data::names::fluid::WATER);
    let lava_id = soulshale_data::registry::FLUID.id(soulshale_data::names::fluid::LAVA);
    let mut score = 0;
    for offset in wheel_offsets(block, axis) {
        let p = BlockPos::new(pos.x + offset.0, pos.y + offset.1, pos.z + offset.2);
        if !level.is_loaded(p) {
            continue;
        }
        let fluid = level.fluid(p);
        if fluid.is_empty() {
            continue;
        }
        let fluid_type = fluid.info().fluid;
        let water = Some(fluid_type) == water_id;
        let lava = Some(fluid_type) == lava_id;
        if !water && !lava {
            continue;
        }
        let flow = crate::mob::living::fluid_flow(level, facts, p, fluid, water);
        let flow = (flow.x * mask.0, flow.y * mask.1, flow.z * mask.2);
        let len_sq = flow.0 * flow.0 + flow.1 * flow.1 + flow.2 * flow.2;
        if len_sq == 0.0 {
            continue;
        }
        let inv = 1.0 / len_sq.sqrt();
        let flow = (flow.0 * inv, flow.1 * inv, flow.2 * inv);
        let len =
            (f64::from(offset.0 * offset.0 + offset.1 * offset.1 + offset.2 * offset.2)).sqrt();
        let offset_unit = (
            f64::from(offset.0) / len,
            f64::from(offset.1) / len,
            f64::from(offset.2) / len,
        );
        let rotated = rotate_90(offset_unit, axis);
        let dot = flow.0 * rotated.0 + flow.1 * rotated.1 + flow.2 * rotated.2;
        if dot.abs() > 0.5 {
            score += if dot > 0.0 { 1 } else { -1 };
        }
    }
    score
}

/// Water wheel generated speed (`WaterWheelBlockEntity.getGeneratedSpeed`): clamped flow score
/// times 8 divided by the wheel size (1 for the small wheel, 2 for the large one).
fn water_wheel_speed(flow_score: i32, block: KineticBlock) -> f32 {
    let size = if block == KineticBlock::LargeWaterWheel {
        2.0
    } else {
        1.0
    };
    flow_score.clamp(-1, 1) as f32 * 8.0 / size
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
    // `(position, state, block, ratio, direction back to the driving predecessor)`.
    queue.push_back((root, root_state, root_block, 1.0_f32, None));
    while let Some((pos, state, block, ratio, entry)) = queue.pop_front() {
        for offset in NEIGHBOUR_OFFSETS {
            let neighbor = BlockPos::new(pos.x + offset.0, pos.y + offset.1, pos.z + offset.2);
            if seen.contains(&neighbor) {
                continue;
            }
            let Some((neighbor_state, neighbor_block)) = kinetic_at(level, neighbor) else {
                continue;
            };
            let modifier =
                speed_modifier(block, state, neighbor_block, neighbor_state, offset, entry);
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
                queue.push_back((
                    neighbor,
                    neighbor_state,
                    neighbor_block,
                    next_ratio,
                    Some((-offset.0, -offset.1, -offset.2)),
                ));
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
    let mut state = state;
    // `ClutchBlock`/`GearshiftBlock.neighborChanged`: the `powered` state tracks
    // `Level.hasNeighborSignal` (checked here every tick instead of via block updates, since
    // dynamic blocks have no vanilla neighbour-update hook).
    if matches!(block, KineticBlock::Clutch | KineticBlock::Gearshift)
        && let Some(updated) = state.with_by_name("powered", {
            if level.has_neighbor_signal(pos) {
                "true"
            } else {
                "false"
            }
        })
        && updated != state
    {
        level.set_block(pos, updated, crate::update::CLIENTS);
        state = updated;
    }
    let Some(BlockEntity::Dynamic(own)) = level.block_entity(pos) else {
        return;
    };
    let source = source_of(&own.data);
    let own_ticks = own.ticks;
    let is_source = matches!(
        block,
        KineticBlock::Motor | KineticBlock::WaterWheel | KineticBlock::LargeWaterWheel
    );
    let mut notify = false;

    if is_source {
        // Motors and water wheels are their own source: the motor's speed comes from
        // ScrollValue/facing, a water wheel's from its water flow score (lazily every 20 ticks).
        let generated = match block {
            KineticBlock::Motor => motor_generated_speed(state, &own.data),
            KineticBlock::WaterWheel | KineticBlock::LargeWaterWheel => {
                let score = if own_ticks % 20 == 0 {
                    let computed = flow_score(level, pos, state, block);
                    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
                        entity.data.insert(FLOW_SCORE_KEY, Tag::Int(computed));
                    }
                    computed
                } else {
                    i32::try_from(int_of(&own.data, FLOW_SCORE_KEY, 0)).unwrap_or(0)
                };
                water_wheel_speed(score, block)
            }
            _ => 0.0,
        };
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            let speed_changed = (speed_of(&entity.data) - generated).abs() > f32::EPSILON;
            let had_source = entity.data.get(SOURCE_KEY).is_some();
            entity.data.insert(SPEED_KEY, Tag::Float(generated));
            entity.data.remove(SOURCE_KEY);
            entity.data.insert(
                NET_TICK_KEY,
                Tag::Long(i64::try_from(own_ticks).unwrap_or(i64::MAX)),
            );
            notify = speed_changed || had_source;
        }
        let reached = traverse(level, pos, state, block, generated);
        apply(level, reached, pos, state, generated, own_ticks);
    } else if source.is_none() || source == Some(pos) {
        // A `simple_kinetic` block without an external source drives its own network when its
        // Speed is non-zero. An idle block (Speed 0) does not clear its neighbours: driven
        // blocks stop on their own once their source's Speed is 0 or their net marker is stale.
        let speed = speed_of(&own.data);
        if source == Some(pos) {
            if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos)
                && entity.data.remove(SOURCE_KEY).is_some()
            {
                notify = true;
            }
        }
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            entity.data.insert(
                NET_TICK_KEY,
                Tag::Long(i64::try_from(own_ticks).unwrap_or(i64::MAX)),
            );
        }
        if speed.abs() > f32::EPSILON {
            let reached = traverse(level, pos, state, block, speed);
            apply(level, reached, pos, state, speed, own_ticks);
        }
    } else if let Some(root) = source {
        // A driven block stays driven only while its source is an active kinetic source that
        // propagated to it recently (a broken connection stops updating the tick marker).
        let net_tick = int_of(&own.data, NET_TICK_KEY, -1);
        let root_speed = kinetic_at(level, root).and_then(|(root_state, root_block)| {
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
                let mut changed = false;
                if speed_of(&entity.data) != 0.0 {
                    entity.data.insert(SPEED_KEY, Tag::Float(0.0));
                    changed = true;
                }
                for key in [
                    SOURCE_KEY,
                    NET_TICK_KEY,
                    STRESS_KEY,
                    CAPACITY_KEY,
                    OVERSTRESSED_KEY,
                ] {
                    if entity.data.remove(key).is_some() {
                        changed = true;
                    }
                }
                if changed {
                    notify = true;
                }
            }
        }
    }

    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        let speed = speed_of(&entity.data);
        let overstressed =
            matches!(entity.data.get(OVERSTRESSED_KEY), Some(Tag::Byte(v)) if *v != 0);
        let effective = if overstressed { 0.0 } else { speed };
        let angle = float_of(&entity.data, ANGLE_KEY).unwrap_or(0.0);
        let next = (angle + effective * ANGULAR_PER_SPEED).rem_euclid(360.0);
        entity.data.insert(ANGLE_KEY, Tag::Float(next));
        entity.ticks = entity.ticks.wrapping_add(1);
    }
    if block == KineticBlock::Millstone {
        crate::block::create_machine::tick(level, pos, state);
    }
    if block == KineticBlock::Press {
        crate::block::create_press::tick_press(level, pos, state);
    }
    if block == KineticBlock::CrushingWheel {
        crate::block::create_crusher::update_controllers(level, pos, state);
    }
    if block == KineticBlock::Mixer {
        crate::block::create_mixer::tick_mixer(level, pos, state);
    }
    if block == KineticBlock::Deployer {
        crate::block::create_deployer::tick_deployer(level, pos, state);
    }
    if block == KineticBlock::Saw {
        crate::block::create_saw::tick_saw(level, pos, state);
    }
    if block == KineticBlock::Fan {
        crate::block::create_fan::tick_fan(level, pos, state);
    }
    if notify {
        level.send_block_entity_updated(pos);
    }
}

/// Writes the traversal's speeds, sources and Create's network stress into the reached block
/// entities. Overstress uses `Σ impact × |speed|` against `Σ capacity × |source speed|`
/// (Create's `KineticNetwork` formula) when the source declares a positive capacity.
fn apply(
    level: &mut Level,
    reached: Vec<Reached>,
    root: BlockPos,
    root_state: BlockState,
    root_speed: f32,
    root_ticks: u64,
) {
    let active_speed = root_speed.abs() > f32::EPSILON;
    let (root_impact, root_capacity) = soulshale_data::dynamic::stress_of(root_state.block());
    let mut total_stress = root_impact * root_speed.abs();
    let mut total_capacity = root_capacity * root_speed.abs();
    let mut states: Vec<Option<BlockState>> = Vec::with_capacity(reached.len());
    for update in &reached {
        if update.active && active_speed {
            let state = level.block(update.pos);
            let (impact, capacity) = soulshale_data::dynamic::stress_of(state.block());
            total_stress += impact * update.speed.abs();
            total_capacity += capacity * update.speed.abs();
            states.push(Some(state));
        } else {
            states.push(None);
        }
    }
    let overstressed = active_speed && total_capacity > 0.0 && total_stress > total_capacity + 1e-4;
    let stress_tag = Tag::Float(total_stress);
    let capacity_tag = Tag::Float(total_capacity);
    let over_tag = Tag::Byte(i8::from(overstressed));
    let mut changed: Vec<BlockPos> = Vec::new();
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(root) {
        let mut mutated = false;
        if active_speed {
            if !float_eq(&entity.data, STRESS_KEY, total_stress) {
                entity.data.insert(STRESS_KEY, stress_tag.clone());
                mutated = true;
            }
            if !float_eq(&entity.data, CAPACITY_KEY, total_capacity) {
                entity.data.insert(CAPACITY_KEY, capacity_tag.clone());
                mutated = true;
            }
            if !matches!(
                entity.data.get(OVERSTRESSED_KEY),
                Some(Tag::Byte(v)) if *v == i8::from(overstressed)
            ) {
                entity.data.insert(OVERSTRESSED_KEY, over_tag.clone());
                mutated = true;
            }
        } else {
            if entity.data.remove(STRESS_KEY).is_some() {
                mutated = true;
            }
            if entity.data.remove(CAPACITY_KEY).is_some() {
                mutated = true;
            }
            if !matches!(entity.data.get(OVERSTRESSED_KEY), Some(Tag::Byte(0))) {
                entity.data.insert(OVERSTRESSED_KEY, Tag::Byte(0));
                mutated = true;
            }
        }
        if mutated {
            changed.push(root);
        }
    }
    let source_tag = Tag::IntArray(vec![root.x, root.y, root.z]);
    let net_tick = Tag::Long(i64::try_from(root_ticks).unwrap_or(i64::MAX));
    for (update, _state) in reached.into_iter().zip(states) {
        let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(update.pos) else {
            continue;
        };
        let mut mutated = false;
        if update.active {
            let current = speed_of(&entity.data);
            if (current - update.speed).abs() > f32::EPSILON {
                entity.data.insert(SPEED_KEY, Tag::Float(update.speed));
                mutated = true;
            }
            if source_of(&entity.data) != Some(root) {
                entity.data.insert(SOURCE_KEY, source_tag.clone());
                mutated = true;
            }
            entity.data.insert(NET_TICK_KEY, net_tick.clone());
            if !float_eq(&entity.data, STRESS_KEY, total_stress) {
                entity.data.insert(STRESS_KEY, stress_tag.clone());
                mutated = true;
            }
            if !float_eq(&entity.data, CAPACITY_KEY, total_capacity) {
                entity.data.insert(CAPACITY_KEY, capacity_tag.clone());
                mutated = true;
            }
            if !matches!(
                entity.data.get(OVERSTRESSED_KEY),
                Some(Tag::Byte(v)) if *v == i8::from(overstressed)
            ) {
                entity.data.insert(OVERSTRESSED_KEY, over_tag.clone());
                mutated = true;
            }
        } else if root_speed == 0.0 {
            if speed_of(&entity.data) != 0.0 {
                entity.data.insert(SPEED_KEY, Tag::Float(0.0));
                mutated = true;
            }
            for key in [SOURCE_KEY, NET_TICK_KEY, STRESS_KEY, CAPACITY_KEY] {
                if entity.data.remove(key).is_some() {
                    mutated = true;
                }
            }
            if !matches!(entity.data.get(OVERSTRESSED_KEY), Some(Tag::Byte(0))) {
                entity.data.insert(OVERSTRESSED_KEY, Tag::Byte(0));
                mutated = true;
            }
        }
        if mutated {
            changed.push(update.pos);
        }
    }
    for pos in changed {
        level.send_block_entity_updated(pos);
    }
}

/// Whether `data[key]` is the float `value` (`Tag::Float` within an epsilon).
fn float_eq(data: &Compound, key: &str, value: f32) -> bool {
    matches!(data.get(key), Some(Tag::Float(v)) if (*v - value).abs() <= f32::EPSILON)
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

    #[test]
    fn water_wheel_offsets_and_speeds_follow_create() {
        let small = wheel_offsets(KineticBlock::WaterWheel, 0);
        assert_eq!(small.len(), 4);
        assert!(small.iter().all(|o| o.0 == 0));
        assert!(small.contains(&(0, 1, 0)) && small.contains(&(0, -1, 0)));
        assert!(small.contains(&(0, 0, 1)) && small.contains(&(0, 0, -1)));
        let large = wheel_offsets(KineticBlock::LargeWaterWheel, 0);
        assert_eq!(large.len(), 12);
        assert!(large.iter().all(|o| o.0 == 0));
        assert!(large.contains(&(0, 2, 0)) && large.contains(&(0, 2, 1)));
        assert!(large.contains(&(0, -1, 2)) && large.contains(&(0, -2, -1)));

        assert_eq!(water_wheel_speed(1, KineticBlock::WaterWheel), 8.0);
        assert_eq!(water_wheel_speed(-1, KineticBlock::WaterWheel), -8.0);
        assert_eq!(water_wheel_speed(3, KineticBlock::WaterWheel), 8.0);
        assert_eq!(water_wheel_speed(1, KineticBlock::LargeWaterWheel), 4.0);
        assert_eq!(water_wheel_speed(-4, KineticBlock::LargeWaterWheel), -4.0);
        assert_eq!(water_wheel_speed(0, KineticBlock::WaterWheel), 0.0);

        // `axis × v`: +90 degrees around the positive axis.
        assert_eq!(rotate_90((0.0, 1.0, 0.0), 0), (0.0, 0.0, 1.0));
        assert_eq!(rotate_90((0.0, 0.0, 1.0), 0), (0.0, -1.0, 0.0));
        assert_eq!(rotate_90((0.0, 0.0, 1.0), 1), (1.0, 0.0, 0.0));
        assert_eq!(rotate_90((1.0, 0.0, 0.0), 2), (0.0, 1.0, 0.0));
    }
}
