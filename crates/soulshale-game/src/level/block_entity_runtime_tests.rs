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
