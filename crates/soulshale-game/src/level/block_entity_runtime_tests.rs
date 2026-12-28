//! Guard of `load_block_entity_nbt` on a live block entity: what Vanilla's `loadAdditional`
//! does not load keeps running.

use crate::compat::block_ids as ids;
use soulshale_base::BlockPos;

use super::block_entity::BlockEntity as E;
use super::tests::flat_level;
use super::update;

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
    assert_eq!(after, before + 3, "the generic ticker advances the tick counter");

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

    let properties = vec![(
        "axis".to_owned(),
        vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
    )];
    let defaults = vec![("axis".to_owned(), "x".to_owned())];
    let cogwheel = soulshale_data::dynamic::register_block_def(
        "kinetictest:cogwheel",
        &properties,
        &defaults,
        Some("create:simple_kinetic"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let shaft = soulshale_data::dynamic::register_block_def(
        "kinetictest:shaft",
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
        entity.data.insert(SPEED_KEY, Tag::Float(16.0));
    }
    for _ in 0..3 {
        super::tests::tick(&mut level);
    }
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
    assert!((driver_angle - 3.0 * 4.8).abs() < 0.01, "driver angle {driver_angle}");
    assert!((driven_angle - 3.0 * 4.8).abs() < 0.01, "driven angle {driven_angle}");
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
    let saved = level.block_entity_nbt(driven).expect("saved driven block entity");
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
