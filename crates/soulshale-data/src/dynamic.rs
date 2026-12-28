//! Runtime registration of blocks and items exported by mods (the NeoForge bridge).
//!
//! Built-in blocks and items keep their generated tables; registered foreign entries get ids
//! after them (`BLOCK_COUNT..BLOCK_CAPACITY`, `ITEMS.len()..`) and states after [`STATE_COUNT`]
//! (`STATE_COUNT..STATE_CAPACITY`). Every dynamic block is currently a plain full solid cube
//! with one state; mod-specific behaviour (Create kinetics, block entities, properties) is not
//! implemented yet. Registering happens at plugin load, before the world and the chunk facts
//! are installed.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::block::{
    BLOCK_CAPACITY, BLOCK_COUNT, BLOCKS, BlockId, BlockInfo, BlockKind, BlockState, SHAPES,
    STATE_COUNT, StateMisc, flags,
};
use crate::fluid::FluidState;
use crate::ident::qualify;
use crate::item::{ITEMS, ItemId, ItemInfo, Rarity};

/// Most dynamic blocks (and states) one server run can register.
pub const MAX_DYNAMIC_BLOCKS: usize = 2048;
/// Most dynamic items one server run can register.
pub const MAX_DYNAMIC_ITEMS: usize = 2048;

fn dynamic() -> &'static Mutex<Dynamic> {
    static DYNAMIC: OnceLock<Mutex<Dynamic>> = OnceLock::new();
    DYNAMIC.get_or_init(|| Mutex::new(Dynamic::default()))
}

#[derive(Default)]
struct Dynamic {
    blocks: Vec<&'static BlockInfo>,
    block_names: HashMap<String, u16>,
    states: Vec<u16>,
    items: Vec<&'static ItemInfo>,
    item_names: HashMap<String, u16>,
}

impl std::fmt::Debug for Dynamic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dynamic")
            .field("blocks", &self.blocks.len())
            .field("items", &self.items.len())
            .finish()
    }
}

/// Facts of a dynamic block state: an opaque solid full cube.
#[inline]
pub fn placeholder_flags() -> u32 {
    flags::SOLID
        | flags::CAN_OCCLUDE
        | flags::SOLID_RENDER
        | flags::PROPAGATES_SKYLIGHT_DOWN
        | flags::USE_SHAPE_FOR_LIGHT_OCCLUSION
        | flags::REDSTONE_CONDUCTOR
        | flags::COLLISION_FULL_BLOCK
}

/// Full-block shape (`SHAPES[1]`).
#[inline]
pub fn placeholder_shape() -> crate::block::Shape {
    SHAPES[1]
}

/// Rarely used facts of a dynamic block state: destroy speed 1.0, full sturdy faces, normal push.
pub fn placeholder_misc() -> &'static StateMisc {
    static MISC: StateMisc = StateMisc {
        destroy_speed: 1.0,
        map_color: 0,
        push_reaction: crate::block::PushReaction::Normal,
        instrument: 0,
        sturdy_full: 0x3f,
        sturdy_center: 0x3f,
        sturdy_rigid: 0x3f,
    };
    &MISC
}

/// Registers a block by registry name (`create:cogwheel`); an existing block (built-in or
/// already registered) returns its id.
pub fn register_block(name: &str) -> Result<BlockId, String> {
    let full = qualify(name).into_owned();
    if full.is_empty() || !full.contains(':') || full.ends_with(':') {
        return Err(format!("invalid block id `{name}`"));
    }
    if let Some(id) = crate::registry::BLOCK.static_id(&full) {
        return Ok(BlockId(id));
    }
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(&id) = state.block_names.get(&full) {
        return Ok(BlockId(id));
    }
    if state.blocks.len() >= MAX_DYNAMIC_BLOCKS {
        return Err(format!(
            "dynamic block registry is full ({MAX_DYNAMIC_BLOCKS} blocks)"
        ));
    }
    let block_id = u16::try_from(BLOCK_COUNT + state.blocks.len())
        .map_err(|_| "block ids exceed u16".to_owned())?;
    let state_id = u16::try_from(STATE_COUNT + state.states.len())
        .map_err(|_| "block state ids exceed u16".to_owned())?;
    if usize::from(state_id) >= crate::block::STATE_CAPACITY {
        return Err(format!(
            "dynamic block state registry is full ({MAX_DYNAMIC_BLOCKS} states)"
        ));
    }
    let leaked: &'static str = Box::leak(full.clone().into_boxed_str());
    let info = Box::leak(Box::new(BlockInfo {
        name: leaked,
        first_state: state_id,
        state_count: 1,
        default_state: state_id,
        properties: &[],
        slots: &[],
        hardness: 1.0,
        blast_resistance: 6.0,
        friction: 0.6,
        speed_factor: 1.0,
        jump_factor: 1.0,
        max_horizontal_offset: 0.0,
        max_vertical_offset: 0.0,
        dynamic_shape: false,
        interactable: false,
        item: u16::MAX,
        block_entity: u16::MAX,
        kind: BlockKind::Block,
        sound: 0,
    }));
    state.blocks.push(info);
    state.states.push(block_id);
    state.block_names.insert(full, block_id);
    Ok(BlockId(block_id))
}

/// Registers an item by registry name (`create:andesite_alloy`); an existing item (built-in or
/// already registered) returns its id. A dynamic item whose name is also a registered block
/// places that block (`ItemInfo::block`).
pub fn register_item(name: &str) -> Result<ItemId, String> {
    let full = qualify(name).into_owned();
    if full.is_empty() || !full.contains(':') || full.ends_with(':') {
        return Err(format!("invalid item id `{name}`"));
    }
    if let Some(id) = crate::registry::ITEM.static_id(&full) {
        return Ok(ItemId(id));
    }
    let static_block = crate::registry::BLOCK.static_id(&full);
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(&id) = state.item_names.get(&full) {
        return Ok(ItemId(id));
    }
    if state.items.len() >= MAX_DYNAMIC_ITEMS {
        return Err(format!(
            "dynamic item registry is full ({MAX_DYNAMIC_ITEMS} items)"
        ));
    }
    let item_id = u16::try_from(ITEMS.len() + state.items.len())
        .map_err(|_| "item ids exceed u16".to_owned())?;
    let block = static_block.or_else(|| state.block_names.get(&full).copied());
    let leaked: &'static str = Box::leak(full.clone().into_boxed_str());
    let info = Box::leak(Box::new(ItemInfo {
        name: leaked,
        max_stack_size: 64,
        max_damage: 0,
        rarity: Rarity::Common,
        block: block.unwrap_or(u16::MAX),
        tool: u16::MAX,
        equip_slot: 255,
        modifiers: &[],
        weapon: None,
        food: None,
        consumable: None,
        use_remainder: "",
        use_cooldown: 0.0,
        use_vibrations: true,
        blocks_attacks: None,
        kinetic_weapon: None,
        piercing_weapon: None,
        attack_range: None,
        minimum_attack_charge: 0.0,
        attack_animation_ticks: 6,
        damage_type: "",
        death_protection: None,
        compostable: "",
        jukebox_song: "",
        block_transformer: "",
        equip_sound: "minecraft:item.armor.equip_generic",
        equip_swappable: false,
        equip_damage_on_hurt: false,
        damage_resistant: "",
    }));
    state.items.push(info);
    state.item_names.insert(full, item_id);
    Ok(ItemId(item_id))
}

/// Info of a dynamic block id (`>= BLOCK_COUNT`).
pub fn block_info(id: u16) -> Option<&'static BlockInfo> {
    let index = usize::from(id).checked_sub(BLOCK_COUNT)?;
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .blocks
        .get(index)
        .copied()
}

/// Info of a dynamic item id (`>= ITEMS.len()`).
pub fn item_info(id: u16) -> Option<&'static ItemInfo> {
    let index = usize::from(id).checked_sub(ITEMS.len())?;
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .items
        .get(index)
        .copied()
}

/// The block of a registered dynamic state id.
pub fn state_block(state: u16) -> Option<u16> {
    let index = usize::from(state).checked_sub(STATE_COUNT)?;
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .states
        .get(index)
        .copied()
}

/// Whether `state` is a registered dynamic state id.
pub fn is_registered_state(state: u16) -> bool {
    state_block(state).is_some()
}

/// Dynamic lookup for a registry name (`minecraft:block`, `minecraft:item`).
pub fn registry_id(registry: &str, name: &str) -> Option<u16> {
    let full = qualify(name);
    let state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    match registry {
        "minecraft:block" => state.block_names.get(full.as_ref()).copied(),
        "minecraft:item" => state.item_names.get(full.as_ref()).copied(),
        _ => None,
    }
}

/// Dynamic reverse lookup for a registry name.
pub fn registry_name(registry: &str, id: u16) -> Option<&'static str> {
    match registry {
        "minecraft:block" => block_info(id).map(|info| info.name),
        "minecraft:item" => item_info(id).map(|info| info.name),
        _ => None,
    }
}

/// Number of registered dynamic blocks.
pub fn dynamic_block_count() -> usize {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .blocks
        .len()
}

/// Number of registered dynamic items.
pub fn dynamic_item_count() -> usize {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .items
        .len()
}

/// Forgets every dynamic registration (tests only).
#[cfg(test)]
pub fn clear_for_tests() {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    *state = Dynamic::default();
}

/// Static facts of a block id with dynamic fallback; `None` only for unregistered ids.
pub fn info_of(block: BlockId) -> Option<&'static BlockInfo> {
    let index = usize::from(block.0);
    if index < BLOCK_COUNT {
        BLOCKS.get(index)
    } else {
        block_info(block.0)
    }
}

/// Fluid of a dynamic state: empty.
#[inline]
pub fn empty_fluid() -> FluidState {
    FluidState(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_blocks_and_items_in_dynamic_namespaces() {
        clear_for_tests();
        let first = register_block("modtest:first_block").unwrap_or_else(|e| panic!("{e}"));
        let second = register_block("modtest:second_block").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(usize::from(first.0), BLOCK_COUNT);
        assert_eq!(usize::from(second.0), BLOCK_COUNT + 1);
        assert_eq!(first.name(), "modtest:first_block");
        assert_eq!(BlockId::by_name("modtest:first_block"), Some(first));
        assert_eq!(
            crate::registry::BLOCK.id("modtest:first_block"),
            Some(first.0)
        );
        let state = first.default_state();
        assert_eq!(state.block(), first);
        assert!(state.is_valid());
        assert!(!state.is_air());
        assert_eq!(state.flags(), placeholder_flags());
        assert_eq!(state.light_dampening(), 15);
        assert_eq!(state.collision_shape(), placeholder_shape());
        assert_eq!(state.properties().count(), 0);

        let item = register_item("modtest:first_block").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(usize::from(item.0), ITEMS.len());
        assert_eq!(item.name(), "modtest:first_block");
        assert_eq!(item.block(), Some(first));
        assert_eq!(ItemId::by_name("modtest:first_block"), Some(item));
        assert_eq!(
            crate::registry::ITEM.id("modtest:first_block"),
            Some(item.0)
        );

        let other = register_item("modtest:first_item").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ItemId::by_name("modtest:first_item"), Some(other));
        assert_eq!(other.block(), None);
        assert_eq!(other.info().max_stack_size, 64);

        // Built-in lookups stay untouched.
        assert_eq!(BlockId::by_name("minecraft:stone"), Some(BlockId(1)));
        assert_eq!(ItemId::by_name("minecraft:diamond").is_some(), true);
        clear_for_tests();
    }
}
