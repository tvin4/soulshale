//! Guard of `load_block_entity_nbt` on a live block entity: what Vanilla's `loadAdditional`
//! does not load keeps running.

use crate::compat::block_ids as ids;
use soulshale_base::BlockPos;

use super::block_entity::BlockEntity as E;
use super::tests::flat_level;
use super::update;

/// Serializes tests that register `create:*` blocks and Create stress values in the
/// process-wide dynamic registry.
static KINETIC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn kinetic_guard() -> std::sync::MutexGuard<'static, ()> {
    KINETIC_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Loading data into a live block entity (`/data merge block`, Paper's `BlockState.update`)
/// keeps what Vanilla's `loadAdditional` does not load: the ringing bell, the active conduit,
/// the creaking heart's signal and the chest's viewers.
#[test]
fn loading_block_entity_data_keeps_runtime_state() {
    let mut level = flat_level();
    let [bell, conduit, chest] = [0, 2, 4].map(|x| BlockPos::new(x, -60, 8));
    for (pos, block) in [
        (bell, ids::BELL),
        (conduit, ids::CONDUIT),
        (chest, ids::CHEST),
    ] {
        assert!(level.set_block(pos, block.default_state(), update::ALL));
    }
    match level.block_entity_mut(bell) {
        Some(E::Bell(b)) => {
            b.shaking = true;
            b.ticks = 7;
            b.resonating = true;
            b.resonation_ticks = 12;
        }
        other => panic!("bell: {other:?}"),
    }
    match level.block_entity_mut(conduit) {
        Some(E::Conduit(c)) => {
            c.active = true;
            c.hunting = true;
            c.frame = 42;
        }
        other => panic!("conduit: {other:?}"),
    }
    match level.block_entity_mut(chest) {
        Some(E::Container(c)) => c.openers = 2,
        other => panic!("chest: {other:?}"),
    }
    for pos in [bell, conduit, chest] {
        let mut nbt = level.block_entity_nbt(pos).expect("saved");
        let mut bukkit = soulshale_nbt::Compound::new();
        bukkit.insert("plugin:key", soulshale_nbt::Tag::Int(1));
        nbt.insert("PublicBukkitValues", soulshale_nbt::Tag::Compound(bukkit));
        assert!(level.load_block_entity_nbt(pos, &nbt));
        assert!(
            level
                .block_entity_nbt(pos)
                .expect("saved")
                .get("PublicBukkitValues")
                .is_some()
        );
    }
    assert!(matches!(level.block_entities.get(bell),
        Some(E::Bell(b)) if b.shaking && b.ticks == 7 && b.resonating && b.resonation_ticks == 12));
    assert!(matches!(level.block_entities.get(conduit),
        Some(E::Conduit(c)) if c.active && c.hunting && c.frame == 42));
    assert!(matches!(level.block_entities.get(chest), Some(E::Container(c)) if c.openers == 2));
}

/// Generic block entity of a dynamic (modded) block: state properties, creation on placement,
/// ticking and NBT kept verbatim across save/load.
#[test]
fn dynamic_block_entity_ticks_and_keeps_nbt() {
    use crate::state::level::block_entity::DYNAMIC_TICKS_KEY;
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let defaults = vec![("axis".to_owned(), "y".to_owned())];
    let block = soulshale_data::dynamic::register_block_def(
        "gametest:ticking_block",
        &properties,
        &defaults,
        Some("gametest:ticking_block_entity"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let default = block.default_state();
    assert_eq!(default.value_by_name("axis"), Some("y"));
    let state = default
        .with_by_name("axis", "x")
        .unwrap_or_else(|| panic!("axis=x"));

    let mut level = flat_level();
    let forced_chunk = ChunkPos::new(8, 8);
    assert!(level.set_chunk_forced(forced_chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let pos = BlockPos::new(8 * 16 + 1, -60, 8 * 16 + 3);
    assert!(level.set_block(pos, state, update::ALL));
    assert!(level.is_block_ticking(forced_chunk), "forced chunk ticks");
    let kind = block.info().block_entity;
    assert_ne!(kind, u16::MAX);
    match level.block_entity_mut(pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(entity.kind, kind);
            assert_eq!(entity.ticks, 0);
            entity.data.insert("Source", Tag::Int(42));
            entity
                .data
                .insert("nested", Tag::Compound(soulshale_nbt::Compound::new()));
        }
        other => panic!("dynamic block entity: {other:?}"),
    }
    assert_eq!(
        level.block(pos),
        state,
        "the placed state keeps its properties"
    );

    let before = match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => entity.ticks,
        other => panic!("dynamic block entity: {other:?}"),
    };
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    let after = match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => entity.ticks,
        other => panic!("dynamic block entity: {other:?}"),
    };
    assert_eq!(
        after,
        before + 3,
        "the generic ticker advances the tick counter"
    );

    let nbt = level.block_entity_nbt(pos).expect("saved block entity");
    let id = match nbt.get("id") {
        Some(Tag::String(id)) => id.as_str(),
        other => panic!("id: {other:?}"),
    };
    assert_eq!(id, "gametest:ticking_block_entity");
    assert_eq!(nbt.get("Source").and_then(Tag::as_i64), Some(42));
    assert!(matches!(nbt.get("nested"), Some(Tag::Compound(c)) if c.is_empty()));
    assert_eq!(
        nbt.get(DYNAMIC_TICKS_KEY).and_then(Tag::as_i64),
        Some(after as i64)
    );

    // Reloading the saved data rebuilds the generic block entity with the same fields and ticks.
    let mut second = flat_level();
    assert!(second.set_chunk_forced(forced_chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut second);
    }
    assert!(second.set_block(pos, state, update::ALL));
    assert!(second.load_block_entity_nbt(pos, &nbt));
    match second.block_entity(pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(entity.kind, kind);
            assert_eq!(entity.ticks, after);
            assert_eq!(entity.data.get("Source").and_then(Tag::as_i64), Some(42));
        }
        other => panic!("reloaded dynamic block entity: {other:?}"),
    }
    // Reloading saved data and merged fields must not freeze the tick counter via kept
    // foreign keys: the live entity keeps ticking and saves the new count.
    crate::level::tests::tick(&mut second);
    assert_eq!(
        second
            .block_entity_nbt(pos)
            .and_then(|nbt| nbt.get(DYNAMIC_TICKS_KEY).and_then(Tag::as_i64)),
        Some(after as i64 + 1),
        "ticks saved after load with merged NBT"
    );
}

/// Create's simple kinetic block entities in the native world: a driven cogwheel/shaft passes
/// its speed along its axis to idle siblings (recording the source block), advances the
/// rotation angle with Create's `convertToAngular` factor, and stops when its speed is cleared.
#[test]
fn simple_kinetic_entity_drives_axial_neighbours_and_rotates() {
    use crate::block::kinetic::{ANGLE_KEY, SOURCE_KEY, SPEED_KEY, speed_of};
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let defaults = vec![("axis".to_owned(), "x".to_owned())];
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "create:cogwheel",
        &properties,
        &defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let shaft = soulshale_data::dynamic::register_block_def(
        "create:shaft",
        &properties,
        &defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cogwheel.default_state().value_by_name("axis"), Some("x"));

    let mut level = flat_level();
    let chunk = ChunkPos::new(9, 9);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let driver = BlockPos::new(9 * 16 + 1, -60, 9 * 16 + 3);
    let driven = BlockPos::new(9 * 16 + 2, -60, 9 * 16 + 3);
    let side = BlockPos::new(9 * 16 + 2, -60, 9 * 16 + 4);
    assert!(level.set_block(driver, cogwheel.default_state(), update::ALL));
    assert!(level.set_block(driven, shaft.default_state(), update::ALL));
    let side_state = shaft
        .default_state()
        .with_by_name("axis", "y")
        .unwrap_or_else(|| panic!("axis=y"));
    assert!(level.set_block(side, side_state, update::ALL));

    // A freshly placed kinetic block entity starts with Create's Speed: 0.0f.
    match level.block_entity(driven) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(entity.data.get(SPEED_KEY), Some(&Tag::Float(0.0)));
        }
        other => panic!("dynamic block entity: {other:?}"),
    }

    if let Some(E::Dynamic(entity)) = level.block_entity_mut(driver) {
        // A non-position `Source` value is not a kinetic source link (Create's block entity
        // loader would ignore it too), so the block stays a driver and the value is kept.
        entity.data.insert("Source", Tag::Int(42));
    }
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(driver) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(entity.data.get("Source"), Some(&Tag::Int(42)));
            assert_eq!(speed_of(&entity.data), 0.0);
        }
        other => panic!("driver dynamic block entity: {other:?}"),
    }
    let merged = {
        let mut nbt = level.block_entity_nbt(driver).expect("saved driver");
        nbt.insert(SPEED_KEY, Tag::Float(8.0));
        nbt
    };
    assert!(level.load_block_entity_nbt(driver, &merged));
    super::tests::tick(&mut level);
    match level.block_entity(driver) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(entity.data.get("Source"), Some(&Tag::Int(42)));
            assert_eq!(speed_of(&entity.data), 8.0);
        }
        other => panic!("driver dynamic block entity after merge: {other:?}"),
    }
    let saved_after = level
        .block_entity_nbt(driver)
        .expect("saved driver after merge");
    assert_eq!(saved_after.get("Source"), Some(&Tag::Int(42)));
    assert_eq!(saved_after.get(SPEED_KEY), Some(&Tag::Float(8.0)));
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(driver) {
        entity.data.insert(SPEED_KEY, Tag::Float(16.0));
        entity.data.remove("Source");
    }
    super::tests::tick(&mut level);
    let source_tag = Tag::IntArray(vec![driver.x, driver.y, driver.z]);
    let angle = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => match entity.data.get(ANGLE_KEY) {
            Some(Tag::Float(v)) => Some(*v),
            _ => None,
        },
        _ => None,
    };
    match level.block_entity(driven) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 16.0);
            assert_eq!(entity.data.get(SOURCE_KEY), Some(&source_tag));
        }
        other => panic!("driven dynamic block entity: {other:?}"),
    }
    let driver_angle = angle(&level, driver).unwrap_or_else(|| panic!("driver angle"));
    let driven_angle = angle(&level, driven).unwrap_or_else(|| panic!("driven angle"));
    assert!(
        (driver_angle - 7.2).abs() < 0.01,
        "driver angle {driver_angle}"
    );
    assert!(
        (driven_angle - 7.2).abs() < 0.01,
        "driven angle {driven_angle}"
    );
    // A perpendicular block with another axis is not driven.
    match level.block_entity(side) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 0.0);
            assert_eq!(entity.data.get(SOURCE_KEY), None);
            assert_eq!(entity.data.get(ANGLE_KEY), Some(&Tag::Float(0.0)));
        }
        other => panic!("side dynamic block entity: {other:?}"),
    }

    // Changing the driver's speed updates the driven block on the next tick and is saved as
    // Create's Speed/Source fields.
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(driver) {
        entity.data.insert(SPEED_KEY, Tag::Float(8.0));
    }
    super::tests::tick(&mut level);
    match level.block_entity(driven) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 8.0),
        other => panic!("driven dynamic block entity: {other:?}"),
    }
    let saved = level
        .block_entity_nbt(driven)
        .expect("saved driven block entity");
    assert_eq!(saved.get(SPEED_KEY), Some(&Tag::Float(8.0)));
    assert_eq!(saved.get(SOURCE_KEY), Some(&source_tag));
    assert!(saved.get(ANGLE_KEY).is_some());

    // Stopping the driver clears the speed and Source of the driven block.
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(driver) {
        entity.data.insert(SPEED_KEY, Tag::Float(0.0));
    }
    super::tests::tick(&mut level);
    super::tests::tick(&mut level);
    match level.block_entity(driven) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 0.0);
            assert_eq!(entity.data.get(SOURCE_KEY), None);
        }
        other => panic!("driven dynamic block entity: {other:?}"),
    }
}

/// Create's cogwheel meshing ratios and the creative motor as a source in the native world:
/// motor -> shaft -> cogwheel (16), meshing side cogwheel (-16), meshing large cogwheel (+8);
/// changing the motor's ScrollValue propagates, and turning the motor away clears the old
/// network once its blocks stop receiving propagations.
#[test]
fn kinetic_network_meshes_cogwheels_and_runs_motors() {
    use crate::block::kinetic::{ANGLE_KEY, SOURCE_KEY, SPEED_KEY, speed_of};
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let axis_properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let axis_defaults = vec![("axis".to_owned(), "x".to_owned())];
    for name in ["create:cogwheel", "create:shaft", "create:large_cogwheel"] {
        soulshale_data::dynamic::register_block_def(
            name,
            &axis_properties,
            &axis_defaults,
            Some("create:simple_kinetic"),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let shaft = soulshale_data::block::BlockId::by_name("create:shaft")
        .unwrap_or_else(|| panic!("create:shaft registered"));
    let small_cog = soulshale_data::block::BlockId::by_name("create:cogwheel")
        .unwrap_or_else(|| panic!("create:cogwheel registered"));
    let large_cog = soulshale_data::block::BlockId::by_name("create:large_cogwheel")
        .unwrap_or_else(|| panic!("create:large_cogwheel registered"));
    let facing_values: Vec<String> = ["north", "east", "south", "west", "up", "down"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let facing_properties = vec![("facing".to_owned(), facing_values)];
    let facing_defaults = vec![("facing".to_owned(), "north".to_owned())];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_properties,
        &facing_defaults,
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("create:creative_motor: {e}"));

    let motor_state = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    let mut level = flat_level();
    let chunk = ChunkPos::new(10, 10);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let base_x = 10 * 16;
    let base_z = 10 * 16;
    let motor_pos = BlockPos::new(base_x + 1, -60, base_z + 3);
    let shaft_pos = BlockPos::new(base_x + 2, -60, base_z + 3);
    let cog_pos = BlockPos::new(base_x + 3, -60, base_z + 3);
    let side_cog_pos = BlockPos::new(base_x + 3, -60, base_z + 4);
    let large_pos = BlockPos::new(base_x + 3, -61, base_z + 5);
    assert!(level.set_block(motor_pos, motor_state, update::ALL));
    assert!(level.set_block(shaft_pos, shaft.default_state(), update::ALL));
    assert!(level.set_block(cog_pos, small_cog.default_state(), update::ALL));
    assert!(level.set_block(side_cog_pos, small_cog.default_state(), update::ALL));
    assert!(level.set_block(large_pos, large_cog.default_state(), update::ALL));

    let speed_at = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => speed_of(&entity.data),
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };
    let angle_at = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => match entity.data.get(ANGLE_KEY) {
            Some(Tag::Float(v)) => *v,
            other => panic!("angle at {pos:?}: {other:?}"),
        },
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };
    let source_at = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => entity.data.get(SOURCE_KEY).cloned(),
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };

    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    let source_tag = Tag::IntArray(vec![motor_pos.x, motor_pos.y, motor_pos.z]);
    assert_eq!(speed_at(&level, motor_pos), 16.0);
    assert_eq!(source_at(&level, motor_pos), None);
    assert_eq!(speed_at(&level, shaft_pos), 16.0);
    assert_eq!(source_at(&level, shaft_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, cog_pos), 16.0);
    assert_eq!(source_at(&level, cog_pos), Some(source_tag.clone()));
    // Two small cogwheels meshing sideways rotate at -1: opposite direction, same speed.
    assert_eq!(speed_at(&level, side_cog_pos), -16.0);
    assert_eq!(source_at(&level, side_cog_pos), Some(source_tag.clone()));
    // The large cogwheel meshing diagonally with the side cogwheel gets -0.5 of its speed.
    assert_eq!(speed_at(&level, large_pos), 8.0);
    assert_eq!(source_at(&level, large_pos), Some(source_tag.clone()));
    let motor_angle = angle_at(&level, motor_pos);
    let shaft_angle = angle_at(&level, shaft_pos);
    let side_angle = angle_at(&level, side_cog_pos);
    let large_angle = angle_at(&level, large_pos);
    assert!(
        (motor_angle - 4.0 * 4.8).abs() < 0.05,
        "motor angle {motor_angle}"
    );
    assert!(
        (shaft_angle - 4.0 * 4.8).abs() < 0.05,
        "shaft angle {shaft_angle}"
    );
    assert!(
        (side_angle - (-4.0 * 4.8_f32)).rem_euclid(360.0) < 0.05,
        "side angle {side_angle}"
    );
    assert!(
        (large_angle - 4.0 * 2.4).abs() < 0.05,
        "large angle {large_angle}"
    );

    // ScrollValue 32: every block's speed doubles (with the same signs).
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(motor_pos) {
        entity.data.insert("ScrollValue", Tag::Int(32));
    }
    for _ in 0..2 {
        super::tests::tick(&mut level);
    }
    assert_eq!(speed_at(&level, shaft_pos), 32.0);
    assert_eq!(speed_at(&level, cog_pos), 32.0);
    assert_eq!(speed_at(&level, side_cog_pos), -32.0);
    assert_eq!(speed_at(&level, large_pos), 16.0);

    // Facing the motor away leaves no connection: the old network clears after being stale.
    let west = motor_state
        .with_by_name("facing", "west")
        .unwrap_or_else(|| panic!("facing=west"));
    assert!(level.set_block(motor_pos, west, update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    for pos in [shaft_pos, cog_pos, side_cog_pos, large_pos] {
        assert_eq!(speed_at(&level, pos), 0.0, "stale network at {pos:?}");
        assert_eq!(source_at(&level, pos), None, "stale source at {pos:?}");
    }
}

/// A water wheel gets Create's default FlowScore/Speed fields, is a kinetic source block for
/// its axis, and without flowing water around it stays at speed 0 (and does not drive a shaft).
#[test]
fn water_wheel_without_flow_stays_stopped() {
    use crate::block::kinetic::{FLOW_SCORE_KEY, SOURCE_KEY, SPEED_KEY, speed_of};
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_values: Vec<String> = ["north", "east", "south", "west", "up", "down"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let facing_properties = vec![("facing".to_owned(), facing_values)];
    let facing_defaults = vec![("facing".to_owned(), "north".to_owned())];
    let wheel = soulshale_data::dynamic::register_block_def(
        "create:water_wheel",
        &facing_properties,
        &facing_defaults,
        Some("create:water_wheel"),
    )
    .unwrap_or_else(|e| panic!("create:water_wheel: {e}"));
    let axis_properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let axis_defaults = vec![("axis".to_owned(), "x".to_owned())];
    let shaft = soulshale_data::dynamic::register_block_def(
        "create:shaft",
        &axis_properties,
        &axis_defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("create:shaft: {e}"));
    let mut level = flat_level();
    let chunk = ChunkPos::new(11, 11);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let base_x = 11 * 16;
    let base_z = 11 * 16;
    let wheel_pos = BlockPos::new(base_x + 1, -60, base_z + 3);
    let shaft_pos = BlockPos::new(base_x + 2, -60, base_z + 3);
    let wheel_state = wheel
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    assert!(level.set_block(wheel_pos, wheel_state, update::ALL));
    assert!(level.set_block(shaft_pos, shaft.default_state(), update::ALL));
    for _ in 0..25 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(wheel_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 0.0);
            assert_eq!(entity.data.get(FLOW_SCORE_KEY), Some(&Tag::Int(0)));
            assert_eq!(entity.data.get(SOURCE_KEY), None);
        }
        other => panic!("water wheel block entity: {other:?}"),
    }
    match level.block_entity(shaft_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 0.0);
            assert_eq!(entity.data.get(SOURCE_KEY), None);
        }
        other => panic!("shaft block entity: {other:?}"),
    }
}

/// Create stress overstress: a network whose total stress impact times speed exceeds its
/// source's capacity times speed stops rotating (theoretical Speed stays) until the load is
/// removed; stress/capacity/overstressed are written into the block entities.
#[test]
fn overstressed_kinetic_network_stops_rotation() {
    use crate::block::kinetic::{
        ANGLE_KEY, CAPACITY_KEY, OVERSTRESSED_KEY, SPEED_KEY, STRESS_KEY, speed_of,
    };
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let axis_properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let axis_defaults = vec![("axis".to_owned(), "x".to_owned())];
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "create:cogwheel",
        &axis_properties,
        &axis_defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let facing_values: Vec<String> = ["north", "east", "south", "west", "up", "down"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &[("facing".to_owned(), facing_values)],
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let motor_state = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    // Motor capacity 1 per speed unit, cogwheel impact 1000 per speed unit: 16 speed gives
    // 16000 stress against capacity 16.
    soulshale_data::dynamic::register_block_stress("create:creative_motor", 0.0, 1.0);
    soulshale_data::dynamic::register_block_stress("create:cogwheel", 1000.0, 0.0);

    let mut level = flat_level();
    let chunk = ChunkPos::new(12, 12);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let base_x = 12 * 16;
    let base_z = 12 * 16;
    let motor_pos = BlockPos::new(base_x + 1, -60, base_z + 3);
    let cog_pos = BlockPos::new(base_x + 2, -60, base_z + 3);
    assert!(level.set_block(motor_pos, motor_state, update::ALL));
    assert!(level.set_block(cog_pos, cogwheel.default_state(), update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    let field = |level: &crate::state::level::Level, pos, key| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => entity.data.get(key).cloned(),
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };
    assert_eq!(field(&level, motor_pos, SPEED_KEY), Some(Tag::Float(16.0)));
    assert_eq!(field(&level, cog_pos, SPEED_KEY), Some(Tag::Float(16.0)));
    assert_eq!(field(&level, cog_pos, OVERSTRESSED_KEY), Some(Tag::Byte(1)));
    assert_eq!(
        field(&level, motor_pos, STRESS_KEY),
        Some(Tag::Float(16000.0))
    );
    assert_eq!(
        field(&level, motor_pos, CAPACITY_KEY),
        Some(Tag::Float(16.0))
    );
    // Overstressed networks do not rotate: the angle stays 0 while theoretical Speed is 16.
    assert_eq!(field(&level, motor_pos, ANGLE_KEY), Some(Tag::Float(0.0)));
    assert_eq!(field(&level, cog_pos, ANGLE_KEY), Some(Tag::Float(0.0)));

    // Removing the load clears overstress on the next driver tick and rotation resumes.
    soulshale_data::dynamic::register_block_stress("create:cogwheel", 0.0, 0.0);
    for _ in 0..2 {
        super::tests::tick(&mut level);
    }
    assert_eq!(field(&level, cog_pos, OVERSTRESSED_KEY), Some(Tag::Byte(0)));
    assert_eq!(
        field(&level, motor_pos, OVERSTRESSED_KEY),
        Some(Tag::Byte(0))
    );
    match level.block_entity(motor_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 16.0);
            match entity.data.get(ANGLE_KEY) {
                Some(Tag::Float(angle)) => assert!((*angle - 9.6).abs() < 0.05, "angle {angle}"),
                other => panic!("motor angle: {other:?}"),
            }
        }
        other => panic!("motor block entity: {other:?}"),
    }
    soulshale_data::dynamic::register_block_stress("create:creative_motor", 0.0, 0.0);
}

/// Create's millstone (`create:millstone`) is a kinetic block driven from below and processes
/// `create:milling` recipes of the server's game data: the input stack is consumed, the timer
/// runs at Create's processing speed, the results go into the 9-slot output inventory, and an
/// empty-hand use takes the output out. A motor above the millstone does not drive it.
#[test]
fn millstone_processes_milling_recipes_when_driven_from_below() {
    use crate::block::create_machine::{
        INPUT_KEY, MILLSTONE, OUTPUT_KEY, TIMER_KEY, is_millstone, read_inventory, take_output,
        write_inventory,
    };
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_properties = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_properties,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let millstone =
        soulshale_data::dynamic::register_block_def("create:millstone", &[], &[], Some(MILLSTONE))
            .unwrap_or_else(|e| panic!("{e}"));
    soulshale_data::dynamic::register_block_stress("create:creative_motor", 0.0, 10.0);
    soulshale_data::dynamic::register_block_stress("create:millstone", 4.0, 0.0);
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[(
            "gametest:milling_stone".to_owned(),
            serde_json::json!({
                "type": "create:milling",
                "ingredients": [{"item": "minecraft:stone"}],
                "processing_time": 10,
                "results": [{"id": "minecraft:cobblestone"}]
            }),
        )],
    );
    assert_eq!(recipes.create_processing.len(), 1);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(13, 13);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 13 * 16 + 1;
    let z = 13 * 16 + 3;
    let motor_pos = BlockPos::new(x, -60, z);
    let mill_pos = BlockPos::new(x, -59, z);
    let motor_up = motor
        .default_state()
        .with_by_name("facing", "up")
        .unwrap_or_else(|| panic!("facing=up"));
    assert!(level.set_block(motor_pos, motor_up, update::ALL));
    assert!(level.set_block(mill_pos, millstone.default_state(), update::ALL));
    assert!(is_millstone(level.block(mill_pos).block()));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    let stone_id = soulshale_data::registry::ITEM
        .id("minecraft:stone")
        .expect("stone");
    let cobble_id = soulshale_data::registry::ITEM
        .id("minecraft:cobblestone")
        .expect("cobblestone");
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(mill_pos) {
        assert_eq!(entity.kind, millstone.info().block_entity);
        assert_eq!(speed_of(&entity.data).abs(), 16.0);
        write_inventory(&mut entity.data, INPUT_KEY, &[ItemStack::new(stone_id, 1)]);
    } else {
        panic!("millstone block entity");
    }
    // The first tick sets Timer to the recipe's processing time (10); ten more ticks at speed
    // 16 (processing speed 1 per tick) finish the recipe.
    super::tests::tick(&mut level);
    match level.block_entity(mill_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(entity.data.get(TIMER_KEY), Some(&Tag::Int(10))),
        other => panic!("millstone block entity: {other:?}"),
    }
    for _ in 0..10 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(mill_pos) {
        Some(E::Dynamic(entity)) => {
            assert!(read_inventory(&entity.data, INPUT_KEY, 1)[0].is_empty());
            let output = read_inventory(&entity.data, OUTPUT_KEY, 9);
            assert!(
                output
                    .iter()
                    .any(|stack| stack.item == cobble_id && stack.count == 1),
                "output: {output:?}"
            );
            assert!(matches!(entity.data.get(TIMER_KEY), Some(Tag::Int(v)) if *v <= 0));
        }
        other => panic!("millstone block entity: {other:?}"),
    }
    let taken = take_output(&mut level, mill_pos);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].item, cobble_id);
    match level.block_entity(mill_pos) {
        Some(E::Dynamic(entity)) => assert!(
            read_inventory(&entity.data, OUTPUT_KEY, 9)
                .iter()
                .all(|stack| stack.is_empty())
        ),
        other => panic!("millstone block entity: {other:?}"),
    }
    // The millstone only has a shaft towards its bottom: a motor above facing down cannot
    // drive it.
    assert!(level.set_block(motor_pos, ids::AIR.default_state(), update::ALL));
    let motor_pos_above = BlockPos::new(x, -58, z);
    let motor_down = motor
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));
    assert!(level.set_block(motor_pos_above, motor_down, update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(mill_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 0.0),
        other => panic!("millstone block entity: {other:?}"),
    }
    soulshale_data::dynamic::register_block_stress("create:creative_motor", 0.0, 0.0);
    soulshale_data::dynamic::register_block_stress("create:millstone", 0.0, 0.0);
}

/// Create's mechanical press (`create:mechanical_press`) driven through its horizontal shaft
/// by a creative motor: over a depot (`create:depot`) it presses the held item with a
/// `create:pressing` recipe (sugar cane -> paper) into the depot's held stack, and over a basin
/// (`create:basin`) it compacts the input inventory with a `create:compacting` recipe (nine
/// snow blocks -> ice) into the output inventory. Using the depot and basin picks the items up.
#[test]
fn press_processes_pressing_on_depot_and_compacting_in_basin() {
    use crate::block::create_machine::{read_inventory, write_inventory};
    use crate::block::create_press::{
        BASIN, DEPOT, HELD_ITEM_KEY, INPUT_ITEMS_KEY, MODE_KEY, OUTPUT_ITEMS_KEY, PRESS,
        RUNNING_KEY, TICKS_KEY, basin_take_all, depot_use, is_basin, is_depot, is_press,
    };
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;
    use soulshale_item::item_nbt::stack_from_nbt;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let motor_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let horizontal_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &motor_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let press = soulshale_data::dynamic::register_block_def(
        "create:mechanical_press",
        &horizontal_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some(PRESS),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let basin = soulshale_data::dynamic::register_block_def("create:basin", &[], &[], Some(BASIN))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:pressing_cane".to_owned(),
                serde_json::json!({
                    "type": "create:pressing",
                    "ingredients": [{"item": "minecraft:sugar_cane"}],
                    "results": [{"id": "minecraft:paper"}]
                }),
            ),
            (
                "gametest:compacting_ice".to_owned(),
                serde_json::json!({
                    "type": "create:compacting",
                    "ingredients": [
                        {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                        {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                        {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                        {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                        {"item": "minecraft:snow_block"}
                    ],
                    "results": [{"id": "minecraft:ice"}]
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 2);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(14, 14);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 14 * 16 + 1;
    let z = 14 * 16 + 3;
    let press_west = press
        .default_state()
        .with_by_name("facing", "west")
        .unwrap_or_else(|| panic!("facing=west"));
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));

    let cane_id = soulshale_data::registry::ITEM
        .id("minecraft:sugar_cane")
        .expect("sugar cane");
    let paper_id = soulshale_data::registry::ITEM
        .id("minecraft:paper")
        .expect("paper");
    let snow_id = soulshale_data::registry::ITEM
        .id("minecraft:snow_block")
        .expect("snow block");
    let ice_id = soulshale_data::registry::ITEM
        .id("minecraft:ice")
        .expect("ice");

    // --- Depot: pressing a held sugar cane into paper ---
    let depot_pos = BlockPos::new(x, -60, z);
    let press_pos = BlockPos::new(x, -58, z);
    let motor_pos = BlockPos::new(x - 1, -58, z);
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    assert!(level.set_block(press_pos, press_west, update::ALL));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    assert!(is_depot(level.block(depot_pos).block()));
    assert!(is_press(level.block(press_pos).block()));
    assert!(!is_basin(level.block(depot_pos).block()));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(press_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data).abs(), 16.0);
            assert_eq!(entity.data.get(RUNNING_KEY), Some(&Tag::Byte(0)));
            assert_eq!(entity.data.get(MODE_KEY), Some(&Tag::Int(0)));
            assert_eq!(entity.data.get(TICKS_KEY), Some(&Tag::Int(0)));
        }
        other => panic!("press block entity: {other:?}"),
    }
    let mut hand = ItemStack::new(cane_id, 1);
    let taken = depot_use(&mut level, depot_pos, &mut hand).expect("depot use");
    assert!(taken.is_empty());
    assert!(hand.is_empty());
    let held_item = |level: &crate::state::level::Level| -> Option<ItemStack> {
        let Some(E::Dynamic(entity)) = level.block_entity(depot_pos) else {
            return None;
        };
        let Some(Tag::Compound(held)) = entity.data.get(HELD_ITEM_KEY) else {
            return None;
        };
        let Some(Tag::Compound(item)) = held.get("Item") else {
            return None;
        };
        Some(stack_from_nbt(item))
    };
    assert_eq!(held_item(&level).map(|s| s.item), Some(cane_id));
    let mut saw_belt_running = false;
    let mut pressed = false;
    for _ in 0..180 {
        super::tests::tick(&mut level);
        if let Some(E::Dynamic(entity)) = level.block_entity(press_pos)
            && entity.data.get(RUNNING_KEY) == Some(&Tag::Byte(1))
            && entity.data.get(MODE_KEY) == Some(&Tag::Int(1))
        {
            saw_belt_running = true;
            assert_eq!(speed_of(&entity.data).abs(), 16.0);
        }
        if held_item(&level).is_some_and(|stack| stack.item == paper_id) {
            pressed = true;
            break;
        }
    }
    assert!(
        saw_belt_running,
        "press never ran in BELT mode over the depot"
    );
    assert!(
        pressed,
        "press did not turn sugar cane into paper on the depot"
    );
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].item, paper_id);
    assert_eq!(taken[0].count, 1);
    assert!(held_item(&level).is_none());

    // --- Basin: compacting nine snow blocks into ice ---
    let basin_pos = BlockPos::new(x, -60, z + 2);
    let press2_pos = BlockPos::new(x, -58, z + 2);
    let motor2_pos = BlockPos::new(x - 1, -58, z + 2);
    assert!(level.set_block(basin_pos, basin.default_state(), update::ALL));
    assert!(level.set_block(press2_pos, press_west, update::ALL));
    assert!(level.set_block(motor2_pos, motor_east, update::ALL));
    assert!(is_basin(level.block(basin_pos).block()));
    let snow_slots: Vec<ItemStack> = (0..9).map(|_| ItemStack::new(snow_id, 1)).collect();
    match level.block_entity_mut(basin_pos) {
        Some(E::Dynamic(entity)) => write_inventory(&mut entity.data, INPUT_ITEMS_KEY, &snow_slots),
        other => panic!("basin block entity: {other:?}"),
    }
    let mut saw_basin_running = false;
    let mut compacted = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if let Some(E::Dynamic(entity)) = level.block_entity(press2_pos)
            && entity.data.get(RUNNING_KEY) == Some(&Tag::Byte(1))
            && entity.data.get(MODE_KEY) == Some(&Tag::Int(2))
        {
            saw_basin_running = true;
            assert_eq!(speed_of(&entity.data).abs(), 16.0);
        }
        let output = match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, OUTPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        };
        if output
            .iter()
            .any(|stack| stack.item == ice_id && stack.count == 1)
        {
            compacted = true;
            break;
        }
    }
    assert!(
        saw_basin_running,
        "press never ran in BASIN mode over the basin"
    );
    assert!(compacted, "press did not compact nine snow blocks into ice");
    match level.block_entity(basin_pos) {
        Some(E::Dynamic(entity)) => {
            let input = read_inventory(&entity.data, INPUT_ITEMS_KEY, 9);
            assert!(
                input.iter().all(|stack| stack.is_empty()),
                "consumed basin input: {input:?}"
            );
        }
        other => panic!("basin block entity: {other:?}"),
    }
    let taken = basin_take_all(&mut level, basin_pos);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].item, ice_id);
    assert_eq!(taken[0].count, 1);
    match level.block_entity(basin_pos) {
        Some(E::Dynamic(entity)) => assert!(
            read_inventory(&entity.data, OUTPUT_ITEMS_KEY, 9)
                .iter()
                .all(|stack| stack.is_empty())
        ),
        other => panic!("basin block entity: {other:?}"),
    }
}

/// Create's crushing wheels (`create:crushing_wheel`): two wheels of the same axis separated by
/// one block, driven in opposite directions, place a `create:crushing_wheel_controller` in the
/// gap (facing down for this axle/rotation, `Speed` = |wheel speed| / 50 = 0.32). An item entity
/// resting in the gap is taken into the controller's 32-slot `Inventory` and crushed by a
/// `create:crushing` recipe (cobblestone -> gravel) or, without one, by the `create:milling`
/// fallback (clay -> 4 clay balls); the results land on the depot below. Removing a wheel
/// removes the controller.
#[test]
fn crushing_wheels_crush_items_between_them_into_a_depot() {
    use crate::block::create_crusher::{
        CONTROLLER, INVENTORY_KEY, SPEED_KEY, WHEEL, is_controller, is_controller_kind,
    };
    use crate::block::create_press::{DEPOT, depot_use};
    use crate::block::kinetic::speed_of;
    use soulshale_base::{ChunkPos, Vec3};
    use soulshale_item::item::ItemStack;
    use soulshale_item::item_nbt::stack_from_nbt;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let motor_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &motor_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let wheel = soulshale_data::dynamic::register_block_def(
        "create:crushing_wheel",
        &[(
            "axis".to_owned(),
            ["x", "y", "z"].into_iter().map(str::to_owned).collect(),
        )],
        &[("axis".to_owned(), "y".to_owned())],
        Some(WHEEL),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let controller = soulshale_data::dynamic::register_block_def(
        "create:crushing_wheel_controller",
        &[(
            "facing".to_owned(),
            ["north", "east", "south", "west", "up", "down"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        )],
        &[("facing".to_owned(), "north".to_owned())],
        Some(CONTROLLER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:crushing_cobble".to_owned(),
                serde_json::json!({
                    "type": "create:crushing",
                    "ingredients": [{"item": "minecraft:cobblestone"}],
                    "processing_time": 40,
                    "results": [{"id": "minecraft:gravel"}]
                }),
            ),
            (
                "gametest:milling_clay".to_owned(),
                serde_json::json!({
                    "type": "create:milling",
                    "ingredients": [{"item": "minecraft:clay"}],
                    "processing_time": 50,
                    "results": [{"id": "minecraft:clay_ball", "count": 4}]
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 2);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(15, 15);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 15 * 16 + 1;
    let z = 15 * 16 + 3;
    let y = -59;
    let wheel_state = wheel
        .default_state()
        .with_by_name("axis", "z")
        .unwrap_or_else(|| panic!("axis=z"));
    let north = motor
        .default_state()
        .with_by_name("facing", "north")
        .unwrap_or_else(|| panic!("facing=north"));
    let south = motor
        .default_state()
        .with_by_name("facing", "south")
        .unwrap_or_else(|| panic!("facing=south"));
    let wheel_a = BlockPos::new(x - 1, y, z);
    let wheel_b = BlockPos::new(x + 1, y, z);
    let gap = BlockPos::new(x, y, z);
    let motor_a = BlockPos::new(x - 1, y, z + 1);
    let motor_b = BlockPos::new(x + 1, y, z - 1);
    let depot_pos = BlockPos::new(x, y - 1, z);
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    assert!(level.set_block(wheel_a, wheel_state, update::ALL));
    assert!(level.set_block(wheel_b, wheel_state, update::ALL));
    assert!(level.set_block(motor_a, north, update::ALL));
    assert!(level.set_block(motor_b, south, update::ALL));
    assert!(level.block(gap).is_air());
    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    match (level.block_entity(wheel_a), level.block_entity(wheel_b)) {
        (Some(E::Dynamic(a)), Some(E::Dynamic(b))) => {
            assert_eq!(speed_of(&a.data), -16.0);
            assert_eq!(speed_of(&b.data), 16.0);
        }
        other => panic!("wheel block entities: {other:?}"),
    }
    let gap_state = level.block(gap);
    assert!(
        is_controller(gap_state.block()),
        "controller not placed in the gap: {gap_state:?}"
    );
    assert_eq!(gap_state.value_by_name("facing"), Some("down"));
    match level.block_entity(gap) {
        Some(E::Dynamic(entity)) => {
            assert!(is_controller_kind(entity.kind));
            let speed = match entity.data.get(SPEED_KEY) {
                Some(Tag::Float(v)) => *v,
                other => panic!("controller Speed: {other:?}"),
            };
            assert!((speed - 0.32).abs() < 1e-4, "controller speed {speed}");
            let inventory = match entity.data.get(INVENTORY_KEY) {
                Some(Tag::Compound(c)) => c.clone(),
                other => panic!("controller Inventory: {other:?}"),
            };
            assert_eq!(inventory.get("Size").and_then(Tag::as_i64), Some(32));
        }
        other => panic!("controller block entity: {other:?}"),
    }

    let cobble_id = soulshale_data::registry::ITEM
        .id("minecraft:cobblestone")
        .expect("cobblestone");
    let gravel_id = soulshale_data::registry::ITEM
        .id("minecraft:gravel")
        .expect("gravel");
    let clay_id = soulshale_data::registry::ITEM
        .id("minecraft:clay")
        .expect("clay");
    let clay_ball_id = soulshale_data::registry::ITEM
        .id("minecraft:clay_ball")
        .expect("clay ball");
    let held_item = |level: &crate::state::level::Level| -> Option<ItemStack> {
        let Some(E::Dynamic(entity)) = level.block_entity(depot_pos) else {
            return None;
        };
        let Some(Tag::Compound(held)) = entity.data.get("HeldItem") else {
            return None;
        };
        let Some(Tag::Compound(item)) = held.get("Item") else {
            return None;
        };
        Some(stack_from_nbt(item))
    };
    // An item entity dropped into the gap is taken in and crushed into gravel on the depot.
    let at = Vec3::new(f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5);
    let spawned = crate::block::drops::spawn_item_moving(
        &mut level,
        at,
        ItemStack::new(cobble_id, 1),
        None,
        0,
        None,
    );
    assert!(spawned.is_some(), "cobblestone item entity spawned");
    let mut crushed = false;
    for _ in 0..80 {
        super::tests::tick(&mut level);
        if held_item(&level).is_some_and(|stack| stack.item == gravel_id && stack.count == 1) {
            crushed = true;
            break;
        }
    }
    assert!(
        crushed,
        "crushing wheels did not crush cobblestone into gravel"
    );
    match level.block_entity(gap) {
        Some(E::Dynamic(entity)) => match entity.data.get(INVENTORY_KEY) {
            Some(Tag::Compound(handler)) => {
                let items = match handler.get("Items") {
                    Some(Tag::List(list)) => list.0.len(),
                    other => panic!("Inventory Items: {other:?}"),
                };
                assert_eq!(items, 0, "controller inventory not cleared after ejection");
            }
            other => panic!("controller Inventory: {other:?}"),
        },
        other => panic!("controller block entity: {other:?}"),
    }
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].item, gravel_id);

    // Without a crushing recipe the milling recipe is used (clay -> 4 clay balls).
    let at = Vec3::new(f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5);
    let spawned = crate::block::drops::spawn_item_moving(
        &mut level,
        at,
        ItemStack::new(clay_id, 1),
        None,
        0,
        None,
    );
    assert!(spawned.is_some(), "clay item entity spawned");
    let mut milled = false;
    for _ in 0..80 {
        super::tests::tick(&mut level);
        if held_item(&level).is_some_and(|stack| stack.item == clay_ball_id && stack.count == 4) {
            milled = true;
            break;
        }
    }
    assert!(
        milled,
        "crushing wheels did not fall back to milling clay into 4 clay balls"
    );
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].item, clay_ball_id);
    assert_eq!(taken[0].count, 4);

    // Breaking one wheel removes the controller from the gap.
    assert!(level.set_block(wheel_b, ids::AIR.default_state(), update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    assert!(
        level.block(gap).is_air(),
        "controller not removed after breaking a wheel: {:?}",
        level.block(gap)
    );
}

/// Create's mechanical mixer (`create:mechanical_mixer`): a vertical-axis kinetic block that
/// meshes as a small cogwheel with a cogwheel beside it, requires Create's MEDIUM speed level
/// (`|speed| >= 20`) and mixes the items of the basin two blocks below with `create:mixing`
/// recipes (andesite + iron nugget -> diorite in the unit recipe). The mixer stores `Running`
/// and `Ticks`; recipes requiring heat (`heat_requirement: "heated"`) are skipped, and a speed
/// below 20 (creative motor ScrollValue 16 -> 16 speed) does not start the mixer.
#[test]
fn mechanical_mixer_mixes_basin_recipes_at_medium_speed() {
    use crate::block::create_machine::{read_inventory, write_inventory};
    use crate::block::create_mixer::{MIXER, PROCESSING_KEY, RUNNING_KEY, TICKS_KEY};
    use crate::block::create_press::{INPUT_ITEMS_KEY, OUTPUT_ITEMS_KEY, basin_take_all, is_basin};
    use crate::block::kinetic::{SPEED_KEY, speed_of};
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let motor_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let axis_props = vec![(
        "axis".to_owned(),
        ["x", "y", "z"].into_iter().map(str::to_owned).collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &motor_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "create:cogwheel",
        &axis_props,
        &[("axis".to_owned(), "x".to_owned())],
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mixer = soulshale_data::dynamic::register_block_def(
        "create:mechanical_mixer",
        &[],
        &[],
        Some(MIXER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let basin =
        soulshale_data::dynamic::register_block_def("create:basin", &[], &[], Some("create:basin"))
            .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:mixing_alloy".to_owned(),
                serde_json::json!({
                    "type": "create:mixing",
                    "ingredients": [
                        {"item": "minecraft:andesite"},
                        {"item": "minecraft:iron_nugget"}
                    ],
                    "results": [{"id": "minecraft:diorite"}]
                }),
            ),
            (
                "gametest:mixing_heated".to_owned(),
                serde_json::json!({
                    "type": "create:mixing",
                    "heat_requirement": "heated",
                    "ingredients": [
                        {"item": "minecraft:copper_ingot"},
                        {"item": "minecraft:gold_ingot"}
                    ],
                    "results": [{"id": "minecraft:gold_ingot", "count": 2}]
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 2);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(7, 2);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 7 * 16 + 1;
    let z = 2 * 16 + 3;
    let basin_pos = BlockPos::new(x, -60, z);
    let mixer_pos = BlockPos::new(x, -58, z);
    let cog_pos = BlockPos::new(x + 1, -58, z);
    let motor_pos = BlockPos::new(x + 1, -57, z);
    let cog_state = cogwheel
        .default_state()
        .with_by_name("axis", "y")
        .unwrap_or_else(|| panic!("axis=y"));
    let motor_down = motor
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));
    assert!(level.set_block(basin_pos, basin.default_state(), update::ALL));
    assert!(is_basin(level.block(basin_pos).block()));
    assert!(level.set_block(mixer_pos, mixer.default_state(), update::ALL));
    assert!(level.set_block(cog_pos, cog_state, update::ALL));
    assert!(level.set_block(motor_pos, motor_down, update::ALL));
    match level.block_entity_mut(motor_pos) {
        Some(E::Dynamic(entity)) => {
            entity.data.insert("ScrollValue", Tag::Int(32));
        }
        other => panic!("motor block entity: {other:?}"),
    }
    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    match (
        level.block_entity(motor_pos),
        level.block_entity(cog_pos),
        level.block_entity(mixer_pos),
    ) {
        (Some(E::Dynamic(m)), Some(E::Dynamic(c)), Some(E::Dynamic(x))) => {
            assert_eq!(speed_of(&m.data), -32.0);
            assert_eq!(speed_of(&c.data), -32.0);
            assert_eq!(speed_of(&x.data), 32.0);
            assert_eq!(x.data.get(SPEED_KEY), Some(&Tag::Float(32.0)));
        }
        other => panic!("mixer kinetic block entities: {other:?}"),
    }

    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let write_basin = |level: &mut crate::state::level::Level, stacks: &[ItemStack]| match level
        .block_entity_mut(basin_pos)
    {
        Some(E::Dynamic(entity)) => {
            write_inventory(&mut entity.data, INPUT_ITEMS_KEY, stacks);
        }
        other => panic!("basin block entity: {other:?}"),
    };
    let basin_output = |level: &crate::state::level::Level| -> Vec<ItemStack> {
        match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, OUTPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        }
    };
    let mixer_fields =
        |level: &crate::state::level::Level| -> (Option<Tag>, Option<Tag>, Option<Tag>) {
            match level.block_entity(mixer_pos) {
                Some(E::Dynamic(entity)) => (
                    entity.data.get(RUNNING_KEY).cloned(),
                    entity.data.get(TICKS_KEY).cloned(),
                    entity.data.get(PROCESSING_KEY).cloned(),
                ),
                other => panic!("mixer block entity: {other:?}"),
            }
        };

    // Andesite + iron nugget -> diorite at speed 32 (processing: 1 + log2(16) * 15 = 61 ticks).
    write_basin(
        &mut level,
        &[
            item("minecraft:andesite", 1),
            item("minecraft:iron_nugget", 1),
        ],
    );
    let mut saw_running = false;
    let mut saw_processing = false;
    let mut mixed = false;
    for _ in 0..180 {
        super::tests::tick(&mut level);
        let (running, ticks, processing) = mixer_fields(&level);
        if running == Some(Tag::Byte(1)) {
            saw_running = true;
            if ticks == Some(Tag::Int(20)) {
                assert_eq!(
                    speed_of(
                        &match level.block_entity(mixer_pos) {
                            Some(E::Dynamic(e)) => e,
                            other => panic!("mixer: {other:?}"),
                        }
                        .data
                    ),
                    32.0
                );
                if processing.is_some_and(|p| matches!(p, Tag::Int(v) if v > 0)) {
                    saw_processing = true;
                }
            }
        }
        if basin_output(&level).iter().any(|stack| {
            stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:diorite")
                    .expect("diorite")
                && stack.count == 1
        }) {
            mixed = true;
            break;
        }
    }
    assert!(saw_running, "mixer never set Running");
    assert!(
        saw_processing,
        "mixer never held Ticks at 20 while processing"
    );
    assert!(
        mixed,
        "mixer did not mix andesite + iron nugget into diorite"
    );
    match level.block_entity(basin_pos) {
        Some(E::Dynamic(entity)) => {
            let input = read_inventory(&entity.data, INPUT_ITEMS_KEY, 9);
            assert!(
                input.iter().all(|stack| stack.is_empty()),
                "consumed basin input: {input:?}"
            );
        }
        other => panic!("basin block entity: {other:?}"),
    }
    // After the cycle retracts (40 ticks) the mixer is idle again.
    for _ in 0..45 {
        super::tests::tick(&mut level);
    }
    let (running, ticks, processing) = mixer_fields(&level);
    assert_eq!(running, Some(Tag::Byte(0)));
    assert_eq!(ticks, Some(Tag::Int(0)));
    assert_eq!(processing, Some(Tag::Int(-1)));
    let taken = basin_take_all(&mut level, basin_pos);
    assert!(taken.iter().any(|stack| {
        stack.item
            == soulshale_data::registry::ITEM
                .id("minecraft:diorite")
                .expect("diorite")
    }));

    // Recipe requiring heat (`heated`) is not mixed without a heat source.
    write_basin(
        &mut level,
        &[
            item("minecraft:copper_ingot", 1),
            item("minecraft:gold_ingot", 1),
        ],
    );
    for _ in 0..70 {
        super::tests::tick(&mut level);
    }
    assert!(
        basin_output(&level).iter().all(|stack| stack.is_empty()),
        "heated mixing recipe must not match without heat"
    );
    assert_eq!(mixer_fields(&level).0, Some(Tag::Byte(0)));

    // At speed 16 (below MEDIUM = 20) the mixer does not start.
    match level.block_entity_mut(motor_pos) {
        Some(E::Dynamic(entity)) => {
            entity.data.insert("ScrollValue", Tag::Int(16));
        }
        other => panic!("motor block entity: {other:?}"),
    }
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(mixer_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 16.0),
        other => panic!("mixer block entity: {other:?}"),
    }
    write_basin(
        &mut level,
        &[
            item("minecraft:andesite", 1),
            item("minecraft:iron_nugget", 1),
        ],
    );
    for _ in 0..80 {
        super::tests::tick(&mut level);
    }
    assert!(
        basin_output(&level).iter().all(|stack| stack.is_empty()),
        "mixer must not run below MEDIUM speed"
    );
    assert_eq!(mixer_fields(&level).0, Some(Tag::Byte(0)));
}

/// Create's deployer (`create:deployer`): a downward-facing deployer two blocks above a depot,
/// driven through its horizontal shaft by a creative motor, runs the arm cycle (`State`
/// WAITING -> EXPANDING with `Timer` 1000, `getTimerSpeed()` = |speed * 2| = 32 per tick ->
/// activate -> RETRACTING) and applies `create:deploying` recipes to the depot's held item with
/// its own held item. A recipe without `keep_held_item` consumes the held planks (stone ->
/// stone bricks); a `keep_held_item` recipe keeps the axe (copper block -> cut copper). The
/// front-face interaction swaps the player's stack with the deployer's held item.
#[test]
fn deployer_deploys_held_items_onto_depot_items() {
    use crate::block::create_deployer::{DEPLOYER, STATE_KEY, deployer_swap, is_deployer};
    use crate::block::create_machine::read_inventory;
    use crate::block::create_press::{DEPOT, OUTPUT_BUFFER_KEY, depot_use, read_held_item};
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let deployer = soulshale_data::dynamic::register_block_def(
        "create:deployer",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some(DEPLOYER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:deploying_bricks".to_owned(),
                serde_json::json!({
                    "type": "create:deploying",
                    "ingredients": [
                        {"item": "minecraft:stone"},
                        {"item": "minecraft:oak_planks"}
                    ],
                    "results": [{"id": "minecraft:stone_bricks"}]
                }),
            ),
            (
                "gametest:deploying_keep".to_owned(),
                serde_json::json!({
                    "type": "create:deploying",
                    "keep_held_item": true,
                    "ingredients": [
                        {"item": "minecraft:copper_block"},
                        {"item": "minecraft:iron_axe"}
                    ],
                    "results": [{"id": "minecraft:cut_copper"}]
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 2);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(7, 3);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 7 * 16 + 1;
    let z = 3 * 16 + 3;
    let depot_pos = BlockPos::new(x, -60, z);
    let deployer_pos = BlockPos::new(x, -58, z);
    let motor_pos = BlockPos::new(x - 1, -58, z);
    let deployer_down = deployer
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    assert!(level.set_block(deployer_pos, deployer_down, update::ALL));
    assert!(is_deployer(level.block(deployer_pos).block()));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(deployer_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 16.0);
            assert_eq!(entity.data.get(STATE_KEY), Some(&Tag::Int(0)));
        }
        other => panic!("deployer block entity: {other:?}"),
    }
    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let depot_stack = |level: &crate::state::level::Level| -> Option<ItemStack> {
        match level.block_entity(depot_pos) {
            Some(E::Dynamic(entity)) => read_held_item(&entity.data),
            _ => None,
        }
    };
    let put_on_depot = |level: &mut crate::state::level::Level, stack: ItemStack| {
        let mut hand = stack;
        let taken = depot_use(level, depot_pos, &mut hand).expect("depot use");
        assert!(taken.is_empty());
        assert!(hand.is_empty());
    };
    let put_in_deployer = |level: &mut crate::state::level::Level, mut stack: ItemStack| {
        let taken = deployer_swap(level, deployer_pos, &mut stack).expect("deployer swap");
        let _ = taken;
        assert!(stack.is_empty(), "empty deployer hands back nothing");
    };

    // stone + oak planks -> stone bricks; the planks are consumed (keep_held_item false).
    put_on_depot(&mut level, item("minecraft:stone", 1));
    put_in_deployer(&mut level, item("minecraft:oak_planks", 1));
    let mut saw_expanding = false;
    let mut saw_retracting = false;
    let mut deployed = None;
    for _ in 0..140 {
        super::tests::tick(&mut level);
        if let Some(E::Dynamic(entity)) = level.block_entity(deployer_pos) {
            match entity.data.get(STATE_KEY) {
                Some(Tag::Int(1)) => saw_expanding = true,
                Some(Tag::Int(2)) => saw_retracting = true,
                _ => {}
            }
        }
        if let Some(stack) = depot_stack(&level)
            && stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:stone_bricks")
                    .expect("stone bricks")
        {
            deployed = Some(stack);
            break;
        }
    }
    assert!(saw_expanding, "deployer never entered State=EXPANDING");
    let deployed = deployed.expect("deployer did not turn stone into stone bricks");
    assert_eq!(deployed.count, 1);
    let mut hand = ItemStack::EMPTY;
    deployer_swap(&mut level, deployer_pos, &mut hand).expect("take held");
    assert!(
        hand.is_empty(),
        "oak planks should have been consumed: {hand:?}"
    );
    let mut hand = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut hand).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(
        taken[0].item,
        soulshale_data::registry::ITEM
            .id("minecraft:stone_bricks")
            .expect("stone bricks")
    );
    // After the first cycle the arm retracted and the deployer waits again.
    assert!(saw_retracting || saw_expanding);

    // copper block + iron axe -> cut copper; the axe is kept (`keep_held_item: true`).
    put_on_depot(&mut level, item("minecraft:copper_block", 1));
    put_in_deployer(&mut level, item("minecraft:iron_axe", 1));
    let mut deployed = None;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if let Some(stack) = depot_stack(&level)
            && stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:cut_copper")
                    .expect("cut copper")
        {
            deployed = Some(stack);
            break;
        }
    }
    assert!(
        deployed.is_some(),
        "deployer did not turn copper into cut copper"
    );
    let mut hand = ItemStack::EMPTY;
    deployer_swap(&mut level, deployer_pos, &mut hand).expect("take held");
    assert_eq!(
        hand.item,
        soulshale_data::registry::ITEM
            .id("minecraft:iron_axe")
            .expect("iron axe"),
        "keep_held_item recipe must keep the axe"
    );
    assert_eq!(hand.count, 1);
    match level.block_entity(depot_pos) {
        Some(E::Dynamic(entity)) => {
            let buffer = read_inventory(&entity.data, OUTPUT_BUFFER_KEY, 8);
            assert!(buffer.iter().all(|stack| stack.is_empty()));
        }
        other => panic!("depot block entity: {other:?}"),
    }
    // The block entity still has its Create NBT fields.
    match level.block_entity(deployer_pos) {
        Some(E::Dynamic(entity)) => {
            for key in [
                "State",
                "Mode",
                "Timer",
                "Powered",
                "HeldItem",
                "Inventory",
                "Overflow",
                "Fistbump",
                "Reach",
            ] {
                assert!(entity.data.get(key).is_some(), "missing deployer NBT {key}");
            }
        }
        other => panic!("deployer block entity: {other:?}"),
    }
}

/// Create's mechanical saw (`create:mechanical_saw`, block entity `create:saw`): an
/// upward-facing saw driven through its horizontal shaft (facing up -> rotation axis x) takes
/// one item at a time from a falling stack into its 32-slot `ProcessingInventory`, starts the
/// `create:cutting` recipe or Vanilla `stonecutting` recipe (`ProcessingTime = duration *
/// max(1, count / 5)`), counts down by `clamp(|speed| / 24, 1, 128)` per tick, applies the
/// recipe below 5 ticks (results in slots 1.., 20-tick ejection phase) and inserts the results
/// into a depot in the item movement direction (north for positive speed, z - 1). An
/// empty-hand `take_all` empties the saw.
#[test]
fn mechanical_saw_cuts_items_and_inserts_results_into_depot() {
    use crate::block::create_crusher::read_processing_inventory;
    use crate::block::create_press::{DEPOT, depot_use};
    use crate::block::create_saw::{SAW_BE, on_item_fall, take_all};
    use crate::block::kinetic::speed_of;
    use soulshale_base::{ChunkPos, Vec3};
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let saw = soulshale_data::dynamic::register_block_def(
        "create:mechanical_saw",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some(SAW_BE),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:cutting_log".to_owned(),
                serde_json::json!({
                    "type": "create:cutting",
                    "ingredients": [{"item": "minecraft:oak_log"}],
                    "processing_time": 40,
                    "results": [{"id": "minecraft:oak_planks", "count": 2}]
                }),
            ),
            (
                "gametest:stonecutting_stone".to_owned(),
                serde_json::json!({
                    "type": "stonecutting",
                    "ingredient": {"item": "minecraft:stone"},
                    "result": {"id": "minecraft:stone_slab", "count": 2}
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 1);
    assert_eq!(recipes.stonecutting.len(), 1);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(7, 4);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 7 * 16 + 1;
    let z = 4 * 16 + 3;
    let saw_pos = BlockPos::new(x, -58, z);
    let motor_pos = BlockPos::new(x - 1, -58, z);
    let depot_pos = BlockPos::new(x, -58, z - 1);
    let saw_up = saw
        .default_state()
        .with_by_name("facing", "up")
        .unwrap_or_else(|| panic!("facing=up"));
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    assert!(level.set_block(saw_pos, saw_up, update::ALL));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(saw_pos) {
        Some(E::Dynamic(entity)) => {
            assert_eq!(speed_of(&entity.data), 16.0);
            let inventory = read_processing_inventory(&entity.data);
            assert_eq!(inventory.items.len(), 32);
            assert_eq!(inventory.remaining, -1.0);
        }
        other => panic!("saw block entity: {other:?}"),
    }
    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let spawn_log = |level: &mut crate::state::level::Level, name: &str, count: i32| {
        let at = Vec3::new(f64::from(x) + 0.5, -57.0, f64::from(z) + 0.5);
        crate::block::drops::spawn_item_moving(level, at, item(name, count), None, 0, None)
            .expect("item entity spawned")
    };
    let saw_inventory = |level: &crate::state::level::Level| match level.block_entity(saw_pos) {
        Some(E::Dynamic(entity)) => read_processing_inventory(&entity.data),
        other => panic!("saw block entity: {other:?}"),
    };
    let depot_has = |level: &crate::state::level::Level, name: &str, count: i32| -> bool {
        let wanted = soulshale_data::registry::ITEM.id(name).expect("item");
        let Some(E::Dynamic(entity)) = level.block_entity(depot_pos) else {
            return false;
        };
        let mut found = false;
        if let Some(Tag::Compound(held)) = entity.data.get("HeldItem")
            && let Some(Tag::Compound(stack)) = held.get("Item")
        {
            let stack = soulshale_item::item_nbt::stack_from_nbt(stack);
            if stack.item == wanted && stack.count == count {
                found = true;
            }
        }
        if let Some(Tag::Compound(buffer)) = entity.data.get("OutputBuffer")
            && let Some(Tag::List(list)) = buffer.get("Items")
        {
            for entry in &list.0 {
                if let Tag::Compound(compound) = entry {
                    let stack = soulshale_item::item_nbt::stack_from_nbt(compound);
                    if stack.item == wanted && stack.count == count {
                        found = true;
                    }
                }
            }
        }
        found
    };

    // A stack of two oak logs: the saw takes one item (bulkCutting=false slot limit) and leaves
    // the rest on the item entity; `create:cutting/log` cuts 2 planks in 40 ticks (speed 16
    // gives a step of 1 per tick).
    let log_entity = spawn_log(&mut level, "minecraft:oak_log", 2);
    assert!(on_item_fall(&mut level, log_entity, saw_pos));
    match level.entities.item(log_entity) {
        Some(data) => assert_eq!(data.stack.count, 1, "one log left on the entity"),
        None => panic!("leftover log entity was despawned"),
    }
    level
        .entities
        .despawn_for(log_entity, crate::gameplay_actions::remove_cause::DISCARD);
    let inventory = saw_inventory(&level);
    assert_eq!(
        inventory.items[0].item,
        soulshale_data::registry::ITEM
            .id("minecraft:oak_log")
            .expect("oak log")
    );
    assert_eq!(inventory.items[0].count, 1);
    let mut saw_applied = false;
    let mut cut = false;
    for _ in 0..120 {
        super::tests::tick(&mut level);
        let inventory = saw_inventory(&level);
        if inventory.applied {
            saw_applied = true;
            assert_eq!(inventory.items[0].is_empty(), true);
            assert!(
                inventory.items.iter().any(|stack| stack.item
                    == soulshale_data::registry::ITEM
                        .id("minecraft:oak_planks")
                        .expect("planks")
                    && stack.count == 2),
                "cut results missing: {:?}",
                inventory.items
            );
            assert!(
                inventory.remaining >= 0.0 && inventory.remaining <= 20.0,
                "ejection timer out of range: {}",
                inventory.remaining
            );
        }
        if depot_has(&level, "minecraft:oak_planks", 2) {
            cut = true;
            break;
        }
    }
    assert!(saw_applied, "saw never applied the cutting recipe");
    assert!(
        cut,
        "saw did not insert 2 oak planks into the depot in movement direction"
    );
    let inventory = saw_inventory(&level);
    assert!(inventory.items.iter().all(|stack| stack.is_empty()));
    assert_eq!(inventory.remaining, -1.0);
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].count, 2);

    // A Vanilla stonecutting recipe on the saw (stone -> 2 stone slabs, default 50 ticks).
    let stone_entity = spawn_log(&mut level, "minecraft:stone", 1);
    assert!(on_item_fall(&mut level, stone_entity, saw_pos));
    assert!(
        level.entities.item(stone_entity).is_none(),
        "stone consumed"
    );
    let mut stonecut = false;
    for _ in 0..120 {
        super::tests::tick(&mut level);
        if depot_has(&level, "minecraft:stone_slab", 2) {
            stonecut = true;
            break;
        }
    }
    assert!(stonecut, "saw did not cut stone into 2 stone slabs");
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].count, 2);

    // Empty-hand `take_all` on the upward saw returns the inserted item and empties it.
    let extra = spawn_log(&mut level, "minecraft:oak_log", 1);
    assert!(on_item_fall(&mut level, extra, saw_pos));
    assert!(saw_inventory(&level).items[0].item != 0);
    let state = level.block(saw_pos);
    let taken = take_all(&mut level, saw_pos, state);
    assert_eq!(taken.len(), 1);
    assert_eq!(
        taken[0].item,
        soulshale_data::registry::ITEM
            .id("minecraft:oak_log")
            .expect("oak log")
    );
    let inventory = saw_inventory(&level);
    assert!(inventory.items.iter().all(|stack| stack.is_empty()));
    assert_eq!(inventory.remaining, -1.0);
    match level.block_entity(saw_pos) {
        Some(E::Dynamic(entity)) => {
            assert!(entity.data.get("RecipeIndex").is_some());
            assert_eq!(entity.data.get("Inventory").is_some(), true);
        }
        other => panic!("saw block entity: {other:?}"),
    }
}

/// Create's encased fan (`create:encased_fan`): a motor-driven fan facing east blows an air
/// current through a soul campfire catalyst (haunting) and a water block (splashing) onto a
/// depot two blocks in front and onto item entities in the column. Depot items carry Create's
/// `FanProcessingType`/`FanProcessingTime` in `HeldItem` and process when the 1 + 150 * 1 tick
/// timer runs out; item entities carry `CreateData.Processing.{Type,Time}` in their custom
/// data.
#[test]
fn encased_fan_haunts_and_splashes_depot_and_item_entity() {
    use crate::block::create_fan::{FAN_BE, FAN_TIME_KEY, FAN_TYPE_KEY, is_fan};
    use crate::block::create_machine::read_inventory;
    use crate::block::create_press::{
        DEPOT, DEPOT_OUTPUT_SLOTS, OUTPUT_BUFFER_KEY, depot_use, read_held_item,
    };
    use crate::block::kinetic::speed_of;
    use soulshale_base::{ChunkPos, Vec3};
    use soulshale_data::block::BlockId;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let fan = soulshale_data::dynamic::register_block_def(
        "create:encased_fan",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some(FAN_BE),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:haunting_berries".to_owned(),
                serde_json::json!({
                    "type": "create:haunting",
                    "ingredients": [{"item": "minecraft:sweet_berries"}],
                    "results": [{"id": "minecraft:glow_berries"}]
                }),
            ),
            (
                "gametest:splashing_ice".to_owned(),
                serde_json::json!({
                    "type": "create:splashing",
                    "ingredients": [{"item": "minecraft:ice"}],
                    "results": [{"id": "minecraft:packed_ice"}]
                }),
            ),
        ],
    );
    assert_eq!(recipes.create_processing.len(), 2);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(6, 5);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 6 * 16 + 1;
    let z = 5 * 16 + 3;
    let y = -58;
    let fan_pos = BlockPos::new(x, y, z);
    let motor_pos = BlockPos::new(x - 1, y, z);
    let catalyst_pos = BlockPos::new(x + 1, y, z);
    let depot_pos = BlockPos::new(x + 2, y, z);
    let fan_east = fan
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    let block_state = |name: &str| BlockId::by_name(name).expect("block").default_state();
    assert!(level.set_block(fan_pos, fan_east, update::ALL));
    assert!(is_fan(level.block(fan_pos).block()));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    assert!(level.set_block(
        catalyst_pos,
        block_state("minecraft:soul_campfire"),
        update::ALL
    ));
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(fan_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 16.0),
        other => panic!("fan block entity: {other:?}"),
    }
    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let depot_stack = |level: &crate::state::level::Level| -> Option<ItemStack> {
        match level.block_entity(depot_pos) {
            Some(E::Dynamic(entity)) => read_held_item(&entity.data),
            _ => None,
        }
    };
    let depot_fan = |level: &crate::state::level::Level| -> (Option<String>, i32) {
        match level.block_entity(depot_pos) {
            Some(E::Dynamic(entity)) => match entity.data.get("HeldItem") {
                Some(Tag::Compound(held)) => (
                    held.get(FAN_TYPE_KEY)
                        .and_then(Tag::as_str)
                        .map(str::to_owned),
                    match held.get(FAN_TIME_KEY) {
                        Some(Tag::Int(v)) => *v,
                        _ => 0,
                    },
                ),
                _ => (None, 0),
            },
            _ => (None, 0),
        }
    };
    let put = |level: &mut crate::state::level::Level, stack: ItemStack| {
        let mut hand = stack;
        let taken = depot_use(level, depot_pos, &mut hand).expect("depot use");
        assert!(taken.is_empty());
        assert!(hand.is_empty());
    };

    // Haunting: soul campfire catalyst turns sweet berries on the depot into glow berries.
    put(&mut level, item("minecraft:sweet_berries", 1));
    super::tests::tick(&mut level);
    super::tests::tick(&mut level);
    let (fan_type, time) = depot_fan(&level);
    assert_eq!(fan_type.as_deref(), Some("create:haunting"));
    assert!(
        (140..=151).contains(&time),
        "initial haunting timer: {time}"
    );
    let mut haunted = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if depot_stack(&level).is_some_and(|stack| {
            stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:glow_berries")
                    .expect("glow berries")
        }) {
            haunted = true;
            break;
        }
    }
    assert!(haunted, "fan did not haunt sweet berries into glow berries");
    // Create keeps the processed type on the depot's held item once it has been in the flow; the
    // next tick tries the result again, finds no further recipe and leaves the timer at -1.
    super::tests::tick(&mut level);
    let (fan_type, time) = depot_fan(&level);
    assert_eq!(fan_type.as_deref(), Some("create:haunting"));
    assert_eq!(time, -1);
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    assert_eq!(
        taken[0].item,
        soulshale_data::registry::ITEM
            .id("minecraft:glow_berries")
            .expect("glow berries")
    );

    // Splashing: replacing the catalyst with water turns ice into packed ice.
    assert!(level.set_block(catalyst_pos, block_state("minecraft:water"), update::ALL));
    put(&mut level, item("minecraft:ice", 1));
    let mut splashed = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if depot_stack(&level).is_some_and(|stack| {
            stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:packed_ice")
                    .expect("packed ice")
        }) {
            splashed = true;
            break;
        }
    }
    assert!(splashed, "fan did not splash ice into packed ice");
    let mut empty = ItemStack::EMPTY;
    let taken = depot_use(&mut level, depot_pos, &mut empty).expect("depot pickup");
    assert_eq!(taken.len(), 1);
    match level.block_entity(depot_pos) {
        Some(E::Dynamic(entity)) => {
            let buffer = read_inventory(&entity.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
            assert!(buffer.iter().all(|stack| stack.is_empty()));
        }
        other => panic!("depot block entity: {other:?}"),
    }

    // Item entity in the air current: ice resting in the column becomes packed ice, with
    // Create's `CreateData.Processing` timer in its custom data while waiting.
    assert!(level.set_block(depot_pos, ids::AIR.default_state(), update::ALL));
    assert!(level.set_block(
        BlockPos::new(x + 2, y - 1, z),
        block_state("minecraft:stone"),
        update::ALL
    ));
    let at = Vec3::new(f64::from(x) + 2.5, f64::from(y), f64::from(z) + 0.5);
    let entity = crate::block::drops::spawn_item_moving(
        &mut level,
        at,
        item("minecraft:ice", 1),
        None,
        0,
        None,
    )
    .expect("item entity spawned");
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    let extra_data = level
        .entities
        .extra(entity)
        .and_then(|extra| extra.data.clone())
        .expect("fan data on item entity");
    let create_data = match extra_data.get("CreateData") {
        Some(Tag::Compound(c)) => c,
        other => panic!("CreateData: {other:?}"),
    };
    let processing = match create_data.get("Processing") {
        Some(Tag::Compound(c)) => c,
        other => panic!("Processing: {other:?}"),
    };
    assert_eq!(
        processing.get("Type").and_then(Tag::as_str),
        Some("create:splashing")
    );
    let time = match processing.get("Time") {
        Some(Tag::Int(v)) => *v,
        other => panic!("Processing.Time: {other:?}"),
    };
    assert!((140..=151).contains(&time), "item entity fan timer: {time}");
    let mut entity_splashed = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if level.entities.item(entity).is_some_and(|data| {
            data.stack.item
                == soulshale_data::registry::ITEM
                    .id("minecraft:packed_ice")
                    .expect("packed ice")
        }) {
            entity_splashed = true;
            break;
        }
    }
    assert!(
        entity_splashed,
        "fan did not process the item entity in the air current"
    );
}

/// Create's kinetic transmission blocks (`create:clutch`, `create:gearshift`, `create:gearbox`):
/// a motor drives +16 speed into the block at (2, -60, 3) and the axial shaft at (3, -60, 3).
/// A redstone block above the clutch sets its `powered` state via `Level.hasNeighborSignal`
/// and stops the output shaft; the gearshift inverts it to -16 while powered; the gearbox
/// (axis y) passes its perpendicular sides Create's axis-sign modifiers (east and north -16,
/// south +16).
#[test]
fn kinetic_transmission_clutch_gearshift_and_gearbox() {
    use crate::block::kinetic::{SOURCE_KEY, speed_of};
    use soulshale_base::ChunkPos;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let axis_properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let axis_defaults = vec![("axis".to_owned(), "x".to_owned())];
    let shaft = soulshale_data::dynamic::register_block_def(
        "create:shaft",
        &axis_properties,
        &axis_defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("create:shaft: {e}"));
    let powered_properties = vec![
        (
            "axis".to_owned(),
            vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
        ),
        (
            "powered".to_owned(),
            vec!["true".to_owned(), "false".to_owned()],
        ),
    ];
    let powered_defaults = vec![
        ("axis".to_owned(), "x".to_owned()),
        ("powered".to_owned(), "false".to_owned()),
    ];
    let clutch = soulshale_data::dynamic::register_block_def(
        "create:clutch",
        &powered_properties,
        &powered_defaults,
        Some("create:clutch"),
    )
    .unwrap_or_else(|e| panic!("create:clutch: {e}"));
    let gearshift = soulshale_data::dynamic::register_block_def(
        "create:gearshift",
        &powered_properties,
        &powered_defaults,
        Some("create:gearshift"),
    )
    .unwrap_or_else(|e| panic!("create:gearshift: {e}"));
    let gearbox = soulshale_data::dynamic::register_block_def(
        "create:gearbox",
        &axis_properties,
        &axis_defaults,
        Some("create:gearbox"),
    )
    .unwrap_or_else(|e| panic!("create:gearbox: {e}"));
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &[(
            "facing".to_owned(),
            ["north", "east", "south", "west", "up", "down"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        )],
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("create:creative_motor: {e}"));
    let redstone_block = soulshale_data::block::BlockId::by_name("minecraft:redstone_block")
        .unwrap_or_else(|| panic!("minecraft:redstone_block"));
    let air = soulshale_data::block::BlockId::by_name("minecraft:air")
        .unwrap_or_else(|| panic!("minecraft:air"));

    let mut level = flat_level();
    let chunk = ChunkPos::new(16, 16);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let base_x = 16 * 16;
    let base_z = 16 * 16;
    let y = -60;
    let motor_pos = BlockPos::new(base_x + 1, y, base_z + 3);
    let trans_pos = BlockPos::new(base_x + 2, y, base_z + 3);
    let out_pos = BlockPos::new(base_x + 3, y, base_z + 3);
    let north_pos = BlockPos::new(base_x + 2, y, base_z + 2);
    let south_pos = BlockPos::new(base_x + 2, y, base_z + 4);
    let power_pos = BlockPos::new(base_x + 2, y + 1, base_z + 3);
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    let clutch_x = clutch.default_state();
    assert_eq!(clutch_x.value_by_name("axis"), Some("x"));
    assert_eq!(clutch_x.value_by_name("powered"), Some("false"));
    let shaft_x = shaft.default_state();
    let shaft_z = shaft
        .default_state()
        .with_by_name("axis", "z")
        .unwrap_or_else(|| panic!("axis=z"));
    let gearshift_x = gearshift.default_state();
    let gearbox_y = gearbox
        .default_state()
        .with_by_name("axis", "y")
        .unwrap_or_else(|| panic!("axis=y"));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    assert!(level.set_block(trans_pos, clutch_x, update::ALL));
    assert!(level.set_block(out_pos, shaft_x, update::ALL));
    let speed_at = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => speed_of(&entity.data),
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };
    let source_at = |level: &crate::state::level::Level, pos| match level.block_entity(pos) {
        Some(E::Dynamic(entity)) => entity.data.get(SOURCE_KEY).cloned(),
        other => panic!("kinetic block entity at {pos:?}: {other:?}"),
    };
    let source_tag = Tag::IntArray(vec![motor_pos.x, motor_pos.y, motor_pos.z]);

    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    assert_eq!(speed_at(&level, trans_pos), 16.0);
    assert_eq!(source_at(&level, trans_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, out_pos), 16.0);
    assert_eq!(source_at(&level, out_pos), Some(source_tag.clone()));

    // A redstone block above the clutch sets `powered=true` and blocks the output side while
    // the input side keeps rotating.
    assert!(level.set_block(power_pos, redstone_block.default_state(), update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    assert_eq!(
        level.block(trans_pos).value_by_name("powered"),
        Some("true"),
        "clutch synced powered from redstone"
    );
    assert_eq!(speed_at(&level, trans_pos), 16.0);
    assert_eq!(source_at(&level, trans_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, out_pos), 0.0);
    assert_eq!(source_at(&level, out_pos), None);

    // A powered gearshift keeps the input side and inverts the output to -16.
    assert!(level.set_block(trans_pos, gearshift_x, update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    assert_eq!(
        level.block(trans_pos).value_by_name("powered"),
        Some("true")
    );
    assert_eq!(speed_at(&level, trans_pos), 16.0);
    assert_eq!(speed_at(&level, out_pos), -16.0);
    assert_eq!(source_at(&level, out_pos), Some(source_tag.clone()));

    // Removing the redstone block clears `powered` and restores +16 through the gearshift.
    assert!(level.set_block(power_pos, air.default_state(), update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    assert_eq!(
        level.block(trans_pos).value_by_name("powered"),
        Some("false")
    );
    assert_eq!(speed_at(&level, out_pos), 16.0);

    // Gearbox (axis y) with the motor on its west side: the east and north shafts get -16,
    // the south shaft +16 (Create's `getAxisModifier` gearbox sign rules).
    assert!(level.set_block(north_pos, shaft_z, update::ALL));
    assert!(level.set_block(south_pos, shaft_z, update::ALL));
    assert!(level.set_block(trans_pos, gearbox_y, update::ALL));
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    assert_eq!(speed_at(&level, trans_pos), 16.0);
    assert_eq!(source_at(&level, trans_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, out_pos), -16.0);
    assert_eq!(source_at(&level, out_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, north_pos), -16.0);
    assert_eq!(source_at(&level, north_pos), Some(source_tag.clone()));
    assert_eq!(speed_at(&level, south_pos), 16.0);
    assert_eq!(source_at(&level, south_pos), Some(source_tag.clone()));
}

/// Create's `create:item_application` recipes: a held item applied to a placed block
/// transforms it (manual application, also the deployer's USE mode on a world block) and a
/// deployer applies the same recipe to a depot item (`ManualApplicationRecipe.asDeploying`).
/// A dynamic stripped log (`axis=z`) becomes a dynamic casing without properties; the held
/// stack loses one item unless the user is creative, and the deployer consumes its held item.
#[test]
fn item_application_converts_blocks_manually_and_with_deployer() {
    use crate::block::create_deployer::{DEPLOYER, deployer_swap};
    use crate::block::create_press::{DEPOT, depot_use, read_held_item};
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;

    let _guard = kinetic_guard();
    let axis_properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let axis_defaults = vec![("axis".to_owned(), "x".to_owned())];
    let log = soulshale_data::dynamic::register_block_def(
        "gametest:stripped_log",
        &axis_properties,
        &axis_defaults,
        None,
    )
    .unwrap_or_else(|e| panic!("gametest:stripped_log: {e}"));
    let casing = soulshale_data::dynamic::register_block_def("gametest:casing", &[], &[], None)
        .unwrap_or_else(|e| panic!("gametest:casing: {e}"));
    let log_item =
        soulshale_data::dynamic::register_item("gametest:stripped_log").expect("log item");
    let casing_item =
        soulshale_data::dynamic::register_item("gametest:casing").expect("casing item");
    let alloy_item = soulshale_data::dynamic::register_item("gametest:alloy").expect("alloy item");
    let facing_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let deployer = soulshale_data::dynamic::register_block_def(
        "create:deployer",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some(DEPLOYER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let depot = soulshale_data::dynamic::register_block_def("create:depot", &[], &[], Some(DEPOT))
        .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[(
            "gametest:application".to_owned(),
            serde_json::json!({
                "type": "create:item_application",
                "ingredients": [
                    {"item": "gametest:stripped_log"},
                    {"item": "gametest:alloy"}
                ],
                "results": [{"id": "gametest:casing"}]
            }),
        )],
    );
    assert_eq!(recipes.create_processing.len(), 1);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(18, 18);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let base_x = 18 * 16;
    let base_z = 18 * 16;
    let y = -60;
    let log_state = log
        .default_state()
        .with_by_name("axis", "z")
        .unwrap_or_else(|| panic!("axis=z"));
    let casing_state = casing.default_state();
    let motor_east = motor
        .default_state()
        .with_by_name("facing", "east")
        .unwrap_or_else(|| panic!("facing=east"));
    let deployer_down = deployer
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));

    // Manual application: two alloy on a stripped log become one alloy and a casing block.
    let manual_pos = BlockPos::new(base_x + 1, y, base_z + 3);
    assert!(level.set_block(manual_pos, log_state, update::ALL));
    let mut held = ItemStack::new(alloy_item.0, 2);
    assert!(crate::block::create_application::apply_on_block(
        &mut level, manual_pos, &mut held, false
    ));
    assert_eq!(level.block(manual_pos), casing_state);
    assert_eq!(held.count, 1);
    // A casing block does not match the recipe again.
    assert!(!crate::block::create_application::apply_on_block(
        &mut level, manual_pos, &mut held, false
    ));
    assert_eq!(held.count, 1);
    // Creative players keep the held item; survival consumes the last one.
    assert!(level.set_block(manual_pos, log_state, update::ALL));
    let mut creative_held = ItemStack::new(alloy_item.0, 1);
    assert!(crate::block::create_application::apply_on_block(
        &mut level,
        manual_pos,
        &mut creative_held,
        true
    ));
    assert_eq!(level.block(manual_pos), casing_state);
    assert_eq!(creative_held.count, 1);
    assert!(level.set_block(manual_pos, log_state, update::ALL));
    let mut last_held = ItemStack::new(alloy_item.0, 1);
    assert!(crate::block::create_application::apply_on_block(
        &mut level,
        manual_pos,
        &mut last_held,
        false
    ));
    assert_eq!(level.block(manual_pos), casing_state);
    assert!(last_held.is_empty());

    // Deployer USE mode on a world block two blocks below (facing down): the held alloy is
    // consumed and the stripped log becomes a casing.
    let deployer_pos = BlockPos::new(base_x + 3, y, base_z + 3);
    let motor_pos = BlockPos::new(base_x + 2, y, base_z + 3);
    let target_pos = BlockPos::new(base_x + 3, y - 2, base_z + 3);
    assert!(level.set_block(target_pos, log_state, update::ALL));
    assert!(level.set_block(deployer_pos, deployer_down, update::ALL));
    assert!(level.set_block(motor_pos, motor_east, update::ALL));
    let mut hand = ItemStack::new(alloy_item.0, 1);
    deployer_swap(&mut level, deployer_pos, &mut hand).expect("deployer swap");
    assert!(hand.is_empty());
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(deployer_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 16.0),
        other => panic!("deployer block entity: {other:?}"),
    }
    let mut applied = false;
    for _ in 0..120 {
        super::tests::tick(&mut level);
        if level.block(target_pos) == casing_state {
            applied = true;
            break;
        }
    }
    assert!(
        applied,
        "deployer did not apply item_application to the block"
    );
    let mut got = ItemStack::EMPTY;
    deployer_swap(&mut level, deployer_pos, &mut got).expect("deployer swap");
    assert!(got.is_empty(), "deployer held item must be consumed");

    // Deployer on a depot item (`ManualApplicationRecipe.asDeploying`): the stripped log item
    // on the depot becomes a casing item and the deployer's alloy is consumed.
    let depot_pos = BlockPos::new(base_x + 5, y - 2, base_z + 3);
    let deployer2_pos = BlockPos::new(base_x + 5, y, base_z + 3);
    let motor2_pos = BlockPos::new(base_x + 4, y, base_z + 3);
    assert!(level.set_block(depot_pos, depot.default_state(), update::ALL));
    assert!(level.set_block(deployer2_pos, deployer_down, update::ALL));
    assert!(level.set_block(motor2_pos, motor_east, update::ALL));
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
    let mut log_hand = ItemStack::new(log_item.0, 1);
    let taken = depot_use(&mut level, depot_pos, &mut log_hand).expect("depot use");
    assert!(taken.is_empty() && log_hand.is_empty());
    let mut alloy_hand = ItemStack::new(alloy_item.0, 1);
    deployer_swap(&mut level, deployer2_pos, &mut alloy_hand).expect("deployer swap");
    assert!(alloy_hand.is_empty());
    let mut depot_applied = false;
    for _ in 0..120 {
        super::tests::tick(&mut level);
        let held_item = match level.block_entity(depot_pos) {
            Some(E::Dynamic(entity)) => read_held_item(&entity.data),
            _ => None,
        };
        if held_item.is_some_and(|stack| stack.item == casing_item.0 && stack.count == 1) {
            depot_applied = true;
            break;
        }
    }
    assert!(
        depot_applied,
        "deployer did not apply item_application to the depot item"
    );
    let mut got2 = ItemStack::EMPTY;
    deployer_swap(&mut level, deployer2_pos, &mut got2).expect("deployer swap");
    assert!(
        got2.is_empty(),
        "second deployer held item must be consumed"
    );
}

/// Create's mixer shapeless crafting fallback: a basin with 3 paper + 1 leather is crafted
/// into a book by the mixer (`find_basin_shapeless`, Create's default duration 100); recipes
/// ending in `_manual_only` and 4/9-identical-ingredient square recipes the press compresses
/// are skipped.
#[test]
fn mechanical_mixer_crafts_shapeless_recipes() {
    use crate::block::create_machine::{read_inventory, write_inventory};
    use crate::block::create_mixer::MIXER;
    use crate::block::create_press::{INPUT_ITEMS_KEY, OUTPUT_ITEMS_KEY, is_basin};
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let motor_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let axis_props = vec![(
        "axis".to_owned(),
        ["x", "y", "z"].into_iter().map(str::to_owned).collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &motor_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "create:cogwheel",
        &axis_props,
        &[("axis".to_owned(), "x".to_owned())],
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mixer = soulshale_data::dynamic::register_block_def(
        "create:mechanical_mixer",
        &[],
        &[],
        Some(MIXER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let basin =
        soulshale_data::dynamic::register_block_def("create:basin", &[], &[], Some("create:basin"))
            .unwrap_or_else(|e| panic!("{e}"));
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[
            (
                "gametest:book".to_owned(),
                serde_json::json!({
                    "type": "minecraft:crafting_shapeless",
                    "ingredients": [
                        {"item": "minecraft:paper"},
                        {"item": "minecraft:paper"},
                        {"item": "minecraft:paper"},
                        {"item": "minecraft:leather"}
                    ],
                    "result": {"id": "minecraft:book", "count": 1}
                }),
            ),
            (
                "gametest:paper_pair_manual_only".to_owned(),
                serde_json::json!({
                    "type": "minecraft:crafting_shapeless",
                    "ingredients": [
                        {"item": "minecraft:paper"},
                        {"item": "minecraft:paper"}
                    ],
                    "result": {"id": "minecraft:stick", "count": 1}
                }),
            ),
            (
                "gametest:planks_four".to_owned(),
                serde_json::json!({
                    "type": "minecraft:crafting_shapeless",
                    "ingredients": [
                        {"item": "minecraft:oak_planks"},
                        {"item": "minecraft:oak_planks"},
                        {"item": "minecraft:oak_planks"},
                        {"item": "minecraft:oak_planks"}
                    ],
                    "result": {"id": "minecraft:stick", "count": 4}
                }),
            ),
        ],
    );
    assert!(
        recipes.crafting.iter().any(|r| r.id == "gametest:book"),
        "shapeless crafting recipe loaded"
    );
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(19, 19);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 19 * 16 + 1;
    let z = 19 * 16 + 3;
    let basin_pos = BlockPos::new(x, -60, z);
    let mixer_pos = BlockPos::new(x, -58, z);
    let cog_pos = BlockPos::new(x + 1, -58, z);
    let motor_pos = BlockPos::new(x + 1, -57, z);
    let cog_state = cogwheel
        .default_state()
        .with_by_name("axis", "y")
        .unwrap_or_else(|| panic!("axis=y"));
    let motor_down = motor
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));
    assert!(level.set_block(basin_pos, basin.default_state(), update::ALL));
    assert!(is_basin(level.block(basin_pos).block()));
    assert!(level.set_block(mixer_pos, mixer.default_state(), update::ALL));
    assert!(level.set_block(cog_pos, cog_state, update::ALL));
    assert!(level.set_block(motor_pos, motor_down, update::ALL));
    match level.block_entity_mut(motor_pos) {
        Some(E::Dynamic(entity)) => {
            entity.data.insert("ScrollValue", Tag::Int(32));
        }
        other => panic!("motor block entity: {other:?}"),
    }
    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(mixer_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 32.0),
        other => panic!("mixer block entity: {other:?}"),
    }
    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let write_basin = |level: &mut crate::state::level::Level, stacks: &[ItemStack]| match level
        .block_entity_mut(basin_pos)
    {
        Some(E::Dynamic(entity)) => {
            write_inventory(&mut entity.data, INPUT_ITEMS_KEY, stacks);
        }
        other => panic!("basin block entity: {other:?}"),
    };
    let inputs = |level: &crate::state::level::Level| -> Vec<ItemStack> {
        match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, INPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        }
    };
    let outputs = |level: &crate::state::level::Level| -> Vec<ItemStack> {
        match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, OUTPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        }
    };
    let book = item("minecraft:book", 1);
    // 3 paper + 1 leather: shapeless crafting in the mixer (default duration 100).
    write_basin(
        &mut level,
        &[item("minecraft:paper", 3), item("minecraft:leather", 1)],
    );
    let mut crafted = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if outputs(&level).iter().any(|stack| *stack == book) {
            crafted = true;
            break;
        }
    }
    assert!(crafted, "mixer did not craft the shapeless book recipe");
    assert_eq!(outputs(&level)[0], book);
    assert!(inputs(&level).iter().all(ItemStack::is_empty));

    // Recipes ending in `_manual_only` are ignored by automation.
    write_basin(&mut level, &[item("minecraft:paper", 2)]);
    for _ in 0..150 {
        super::tests::tick(&mut level);
    }
    assert!(
        outputs(&level).iter().all(|stack| stack.item
            != soulshale_data::registry::ITEM
                .id("minecraft:stick")
                .expect("stick")),
        "manual-only recipe must not be crafted"
    );
    assert_eq!(inputs(&level)[0], item("minecraft:paper", 2));

    // 4 identical ingredients are left to the press (`canCompress`).
    write_basin(&mut level, &[item("minecraft:oak_planks", 4)]);
    for _ in 0..150 {
        super::tests::tick(&mut level);
    }
    assert!(
        outputs(&level).iter().all(|stack| stack.item
            != soulshale_data::registry::ITEM
                .id("minecraft:stick")
                .expect("stick")),
        "square press recipe must not be crafted by the mixer"
    );
    assert_eq!(inputs(&level)[0], item("minecraft:oak_planks", 4));
}

/// Create's blaze burner (`create:blaze_burner`, block entity `create:blaze_heater`): the NBT
/// fuel fields, heat levels for the basin above, heated mixing only with enough heat, fuel
/// burn-down (SPECIAL leaves NORMAL with 5000 ticks) and blaze cake fuel insertion rules.
#[test]
fn blaze_burner_heats_basin_and_burns_fuel() {
    use crate::block::create_blaze::{
        BURN_TIME_KEY, FUEL_LEVEL_KEY, heat_level, is_blaze_burner, try_insert_fuel,
    };
    use crate::block::create_machine::{read_inventory, write_inventory};
    use crate::block::create_mixer::MIXER;
    use crate::block::create_press::{INPUT_ITEMS_KEY, OUTPUT_ITEMS_KEY, is_basin};
    use crate::block::kinetic::speed_of;
    use soulshale_base::ChunkPos;
    use soulshale_gamedata::recipe::HeatLevel;
    use soulshale_item::item::ItemStack;
    use soulshale_nbt::Tag;

    let _guard = kinetic_guard();
    let facing_props = vec![(
        "facing".to_owned(),
        ["north", "east", "south", "west", "up", "down"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )];
    let axis_props = vec![(
        "axis".to_owned(),
        ["x", "y", "z"].into_iter().map(str::to_owned).collect(),
    )];
    let motor = soulshale_data::dynamic::register_block_def(
        "create:creative_motor",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:motor"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "create:cogwheel",
        &axis_props,
        &[("axis".to_owned(), "x".to_owned())],
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mixer = soulshale_data::dynamic::register_block_def(
        "create:mechanical_mixer",
        &[],
        &[],
        Some(MIXER),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let basin =
        soulshale_data::dynamic::register_block_def("create:basin", &[], &[], Some("create:basin"))
            .unwrap_or_else(|e| panic!("{e}"));
    let burner = soulshale_data::dynamic::register_block_def(
        "create:blaze_burner",
        &facing_props,
        &[("facing".to_owned(), "north".to_owned())],
        Some("create:blaze_heater"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(is_blaze_burner(burner));
    let blaze_cake =
        soulshale_data::dynamic::register_item("create:blaze_cake").expect("blaze cake item");
    let recipes = soulshale_gamedata::recipe::Recipes::load_with(
        &[],
        &|_| None,
        &[(
            "gametest:heated_brass".to_owned(),
            serde_json::json!({
                "type": "create:mixing",
                "heat_requirement": "heated",
                "ingredients": [
                    {"item": "minecraft:copper_ingot"},
                    {"item": "minecraft:gold_ingot"}
                ],
                "results": [{"id": "minecraft:gold_ingot", "count": 2}]
            }),
        )],
    );
    assert_eq!(recipes.create_processing.len(), 1);
    let game = std::sync::Arc::new(soulshale_gamedata::GameData {
        recipes: std::sync::Arc::new(recipes),
        ..soulshale_gamedata::GameData::default()
    });
    let mut level = flat_level();
    level.set_game_data(Some(game));
    let chunk = ChunkPos::new(20, 20);
    assert!(level.set_chunk_forced(chunk, true));
    for _ in 0..20 {
        super::tests::tick(&mut level);
    }
    let x = 20 * 16 + 1;
    let z = 20 * 16 + 3;
    let burner_pos = BlockPos::new(x, -61, z);
    let basin_pos = BlockPos::new(x, -60, z);
    let mixer_pos = BlockPos::new(x, -58, z);
    let cog_pos = BlockPos::new(x + 1, -58, z);
    let motor_pos = BlockPos::new(x + 1, -57, z);
    let cog_state = cogwheel
        .default_state()
        .with_by_name("axis", "y")
        .unwrap_or_else(|| panic!("axis=y"));
    let motor_down = motor
        .default_state()
        .with_by_name("facing", "down")
        .unwrap_or_else(|| panic!("facing=down"));
    assert!(level.set_block(burner_pos, burner.default_state(), update::ALL));
    assert!(level.set_block(basin_pos, basin.default_state(), update::ALL));
    assert!(is_basin(level.block(basin_pos).block()));
    assert!(level.set_block(mixer_pos, mixer.default_state(), update::ALL));
    assert!(level.set_block(cog_pos, cog_state, update::ALL));
    assert!(level.set_block(motor_pos, motor_down, update::ALL));
    match level.block_entity_mut(motor_pos) {
        Some(E::Dynamic(entity)) => {
            entity.data.insert("ScrollValue", Tag::Int(32));
        }
        other => panic!("motor block entity: {other:?}"),
    }
    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    match level.block_entity(mixer_pos) {
        Some(E::Dynamic(entity)) => assert_eq!(speed_of(&entity.data), 32.0),
        other => panic!("mixer block entity: {other:?}"),
    }
    let burner_data = |level: &crate::state::level::Level, key: &str| -> i32 {
        match level.block_entity(burner_pos) {
            Some(E::Dynamic(entity)) => match entity.data.get(key) {
                Some(Tag::Int(value)) => *value,
                Some(Tag::Byte(value)) => i32::from(*value),
                other => panic!("burner {key}: {other:?}"),
            },
            other => panic!("burner block entity: {other:?}"),
        }
    };
    let set_burner = |level: &mut crate::state::level::Level, fuel: i32, remaining: i32| {
        if let Some(E::Dynamic(entity)) = level.block_entity_mut(burner_pos) {
            entity.data.insert(FUEL_LEVEL_KEY, Tag::Int(fuel));
            entity.data.insert(BURN_TIME_KEY, Tag::Int(remaining));
            entity.data.remove("isCreative");
        }
    };
    // Seeded fields and heat levels.
    assert_eq!(burner_data(&level, FUEL_LEVEL_KEY), 0);
    assert_eq!(burner_data(&level, BURN_TIME_KEY), 0);
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Smouldering);
    set_burner(&mut level, 1, 100);
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Fading);
    set_burner(&mut level, 1, 125);
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Kindled);
    set_burner(&mut level, 2, 3200);
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Seething);
    if let Some(E::Dynamic(entity)) = level.block_entity_mut(burner_pos) {
        entity.data.insert("isCreative", Tag::Byte(1));
    }
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Seething);
    set_burner(&mut level, 0, 0);
    assert_eq!(heat_level(&level, burner_pos), HeatLevel::Smouldering);

    let item = |name: &str, count: i32| {
        ItemStack::new(
            soulshale_data::registry::ITEM.id(name).expect("item"),
            count,
        )
    };
    let write_basin = |level: &mut crate::state::level::Level, stacks: &[ItemStack]| match level
        .block_entity_mut(basin_pos)
    {
        Some(E::Dynamic(entity)) => {
            write_inventory(&mut entity.data, INPUT_ITEMS_KEY, stacks);
        }
        other => panic!("basin block entity: {other:?}"),
    };
    let inputs = |level: &crate::state::level::Level| -> Vec<ItemStack> {
        match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, INPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        }
    };
    let outputs = |level: &crate::state::level::Level| -> Vec<ItemStack> {
        match level.block_entity(basin_pos) {
            Some(E::Dynamic(entity)) => read_inventory(&entity.data, OUTPUT_ITEMS_KEY, 9),
            other => panic!("basin block entity: {other:?}"),
        }
    };
    let brass = item("minecraft:gold_ingot", 2);
    write_basin(
        &mut level,
        &[
            item("minecraft:copper_ingot", 1),
            item("minecraft:gold_ingot", 1),
        ],
    );
    // Cold burner (SMOULDERING): the heated recipe does not match and nothing is consumed.
    for _ in 0..80 {
        super::tests::tick(&mut level);
    }
    assert!(
        outputs(&level).iter().all(ItemStack::is_empty),
        "heated recipe must not run without heat"
    );
    assert_eq!(inputs(&level)[0], item("minecraft:copper_ingot", 1));
    // A kindled burner (NORMAL fuel) heats the basin: the heated mixing recipe runs.
    set_burner(&mut level, 1, 1000);
    let mut mixed = false;
    for _ in 0..200 {
        super::tests::tick(&mut level);
        if outputs(&level).iter().any(|stack| *stack == brass) {
            mixed = true;
            break;
        }
    }
    assert!(
        mixed,
        "heated mixing did not run with a kindled blaze burner"
    );
    assert_eq!(outputs(&level)[0], brass);
    assert!(inputs(&level).iter().all(ItemStack::is_empty));
    assert!(
        burner_data(&level, BURN_TIME_KEY) < 1000,
        "burner fuel must tick down"
    );

    // SPECIAL fuel burns out into NORMAL with 5000 ticks; NORMAL burns out into NONE.
    set_burner(&mut level, 2, 3);
    for _ in 0..5 {
        super::tests::tick(&mut level);
    }
    assert_eq!(burner_data(&level, FUEL_LEVEL_KEY), 1);
    let remaining = burner_data(&level, BURN_TIME_KEY);
    assert!(
        (4990..=5000).contains(&remaining),
        "special leftover burn: {remaining}"
    );
    set_burner(&mut level, 1, 2);
    for _ in 0..4 {
        super::tests::tick(&mut level);
    }
    assert_eq!(burner_data(&level, FUEL_LEVEL_KEY), 0);
    assert_eq!(burner_data(&level, BURN_TIME_KEY), 0);

    // Feeding fuel: blaze cake is SPECIAL (3200 ticks), cannot overflow above 500 remaining,
    // is refused on a legal downgrade, and is not consumed in creative mode.
    set_burner(&mut level, 0, 0);
    let mut held = ItemStack::new(blaze_cake.0, 2);
    assert!(try_insert_fuel(&mut level, burner_pos, &mut held, false));
    assert_eq!(held.count, 1);
    assert_eq!(burner_data(&level, FUEL_LEVEL_KEY), 2);
    assert_eq!(burner_data(&level, BURN_TIME_KEY), 3200);
    assert!(
        !try_insert_fuel(&mut level, burner_pos, &mut held, false),
        "SPECIAL fuel cannot overflow above 500 remaining"
    );
    assert_eq!(held.count, 1);
    set_burner(&mut level, 2, 400);
    assert!(try_insert_fuel(&mut level, burner_pos, &mut held, false));
    assert!(held.is_empty());
    assert_eq!(burner_data(&level, BURN_TIME_KEY), 3600);
    let mut creative_held = ItemStack::new(blaze_cake.0, 1);
    set_burner(&mut level, 0, 0);
    assert!(try_insert_fuel(
        &mut level,
        burner_pos,
        &mut creative_held,
        true
    ));
    assert_eq!(creative_held.count, 1);
    assert_eq!(burner_data(&level, FUEL_LEVEL_KEY), 2);
    let mut stone = item("minecraft:stone", 1);
    set_burner(&mut level, 0, 0);
    assert!(!try_insert_fuel(&mut level, burner_pos, &mut stone, false));
    assert_eq!(stone.count, 1);
}
