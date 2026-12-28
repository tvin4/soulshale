//! Runtime registration of blocks, block entities and items exported by mods (the NeoForge
//! bridge).
//!
//! Built-in blocks and items keep their generated tables; registered foreign entries get ids
//! after them (`BLOCK_COUNT..BLOCK_CAPACITY`, `ITEMS.len()..`) and states after [`STATE_COUNT`]
//! (`STATE_COUNT..STATE_CAPACITY`). Dynamic blocks support the vanilla state properties whose
//! names and value sets exist in [`PROPERTIES`] (sorted by name, last property varies fastest);
//! a dynamic block can have a dynamic block entity type and ticks a generic block entity
//! (see `soulshale-game`). Mod-specific behaviour (Create kinetics, menus, recipes) is not
//! implemented yet. Registering happens at plugin load, before worlds and chunk facts exist.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::block::{
    BLOCK_CAPACITY, BLOCK_COUNT, BLOCKS, BlockId, BlockInfo, BlockKind, BlockState, PROPERTIES,
    SHAPES, STATE_CAPACITY, STATE_COUNT, StateMisc, flags,
};
use crate::fluid::FluidState;
use crate::ident::qualify;
use crate::item::{ITEMS, ItemId, ItemInfo, Rarity};

/// Most dynamic blocks one server run can register.
pub const MAX_DYNAMIC_BLOCKS: usize = 2048;
/// Most dynamic block states one server run can allocate: every remaining `u16` state id
/// (`STATE_COUNT + this == 65_536`). Create 6.0.10 alone registers about 31,400 states.
pub const MAX_DYNAMIC_STATES: usize = 65_536 - STATE_COUNT;
/// Most dynamic items one server run can register.
pub const MAX_DYNAMIC_ITEMS: usize = 2048;
/// Most dynamic block entity types one server run can register.
pub const MAX_DYNAMIC_BLOCK_ENTITIES: usize = 1024;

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
    block_entities: Vec<&'static str>,
    block_entity_names: HashMap<String, u16>,
    stress: HashMap<String, (f32, f32)>,
    wire_state: HashMap<u16, u16>,
    state_from_wire: HashMap<u16, u16>,
    wire_item: HashMap<u16, u16>,
    item_from_wire: HashMap<u16, u16>,
    wire_block_entity: HashMap<u16, u16>,
    block_entity_from_wire: HashMap<u16, u16>,
    wire_menu: HashMap<u16, u16>,
    menu_from_wire: HashMap<u16, u16>,
}

impl std::fmt::Debug for Dynamic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dynamic")
            .field("blocks", &self.blocks.len())
            .field("states", &self.states.len())
            .field("items", &self.items.len())
            .field("block_entities", &self.block_entities.len())
            .finish()
    }
}

/// Facts of a dynamic block state: a solid full collision cube that is transparent to light
/// (modded blocks such as shafts, cogwheels and machines are not full opaque cubes; treating
/// them as opaque would zero the light at their cell and render their models dark).
#[inline]
pub fn placeholder_flags() -> u32 {
    flags::SOLID | flags::SOLID_RENDER | flags::REDSTONE_CONDUCTOR | flags::COLLISION_FULL_BLOCK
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

fn static_block_entity_id(name: &str) -> Option<u16> {
    crate::registry::BLOCK_ENTITY_TYPE.static_id(name)
}

fn register_be_locked(state: &mut Dynamic, name: &str) -> Result<u16, String> {
    let full = qualify(name).into_owned();
    if full.is_empty() || !full.contains(':') || full.ends_with(':') {
        return Err(format!("invalid block entity id `{name}`"));
    }
    if let Some(id) = static_block_entity_id(&full) {
        return Ok(id);
    }
    if let Some(&id) = state.block_entity_names.get(&full) {
        return Ok(id);
    }
    if state.block_entities.len() >= MAX_DYNAMIC_BLOCK_ENTITIES {
        return Err(format!(
            "dynamic block entity registry is full ({MAX_DYNAMIC_BLOCK_ENTITIES} types)"
        ));
    }
    let id = u16::try_from(
        crate::registry::BLOCK_ENTITY_TYPE.entries.len() + state.block_entities.len(),
    )
    .map_err(|_| "block entity ids exceed u16".to_owned())?;
    let leaked: &'static str = Box::leak(full.clone().into_boxed_str());
    state.block_entities.push(leaked);
    state.block_entity_names.insert(full, id);
    Ok(id)
}

/// Registers a dynamic block entity type by registry name; built-in or already registered types
/// return their id.
pub fn register_block_entity_type(name: &str) -> Result<u16, String> {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    register_be_locked(&mut state, name)
}

/// The property index of a vanilla property with this name and value set, if any.
fn property_index(name: &str, values: &[String]) -> Option<u16> {
    let count = values.len();
    for (i, property) in PROPERTIES.iter().enumerate() {
        if property.name != name || property.values.len() != count {
            continue;
        }
        if values
            .iter()
            .all(|value| property.values.contains(&value.as_str()))
        {
            return u16::try_from(i).ok();
        }
    }
    None
}

/// Registers a block by registry name with no properties and no block entity type.
pub fn register_block(name: &str) -> Result<BlockId, String> {
    register_block_def(name, &[], &[], None)
}

/// Registers a block with vanilla state properties (by name and allowed values), the default
/// state's property values and an optional block entity type name. Unknown property names or
/// value sets are skipped (the block gets fewer states) instead of failing the whole
/// registration; a property without a usable default value starts at its first value.
pub fn register_block_def(
    name: &str,
    properties: &[(String, Vec<String>)],
    default_values: &[(String, String)],
    block_entity: Option<&str>,
) -> Result<BlockId, String> {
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

    let mut sorted: Vec<&(String, Vec<String>)> = properties.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut property_indices: Vec<u16> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut state_count: usize = 1;
    for (prop_name, values) in sorted {
        let Some(index) = property_index(prop_name, values) else {
            continue;
        };
        let count = PROPERTIES[usize::from(index)].values.len().max(1);
        let Some(next) = state_count.checked_mul(count) else {
            return Err(format!("block `{full}` has too many states"));
        };
        state_count = next;
        property_indices.push(index);
        counts.push(count);
    }
    let state_offset = state.states.len();
    if state_offset + state_count > MAX_DYNAMIC_STATES {
        return Err(format!(
            "dynamic block state registry is full ({MAX_DYNAMIC_STATES} states; `{full}` needs {state_count})"
        ));
    }
    let first_state = u16::try_from(STATE_COUNT + state_offset)
        .map_err(|_| "block state ids exceed u16".to_owned())?;
    // Same stride layout as `BlockState::value_by_name`: the last property varies fastest.
    let mut default_offset: usize = 0;
    let mut stride = state_count;
    for (&index, &count) in property_indices.iter().zip(&counts) {
        stride /= count;
        let property = &PROPERTIES[usize::from(index)];
        let chosen = default_values
            .iter()
            .find(|(prop_name, _)| prop_name == property.name)
            .and_then(|(_, value)| property.values.iter().position(|v| *v == value.as_str()))
            .unwrap_or(0);
        default_offset += chosen * stride;
    }
    let default_state = first_state
        .checked_add(
            u16::try_from(default_offset)
                .map_err(|_| "default state offset exceeds u16".to_owned())?,
        )
        .ok_or_else(|| "default state id exceeds u16".to_owned())?;
    let block_entity_id = match block_entity {
        Some(be) => register_be_locked(&mut state, be)?,
        None => u16::MAX,
    };
    let leaked: &'static str = Box::leak(full.clone().into_boxed_str());
    let leaked_props: &'static [u16] = Box::leak(property_indices.into_boxed_slice());
    let info = Box::leak(Box::new(BlockInfo {
        name: leaked,
        first_state,
        state_count: u16::try_from(state_count)
            .map_err(|_| "state count exceeds u16".to_owned())?,
        default_state,
        properties: leaked_props,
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
        block_entity: block_entity_id,
        kind: BlockKind::Block,
        sound: 0,
    }));
    state.blocks.push(info);
    for _ in 0..state_count {
        state.states.push(block_id);
    }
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

/// The name of a dynamic block entity type id, if it is a dynamic id.
pub fn block_entity_name(id: u16) -> Option<&'static str> {
    let index = usize::from(id).checked_sub(crate::registry::BLOCK_ENTITY_TYPE.entries.len())?;
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .block_entities
        .get(index)
        .copied()
}

/// Dynamic lookup for a registry name (`minecraft:block`, `minecraft:item`,
/// `minecraft:block_entity_type`).
pub fn registry_id(registry: &str, name: &str) -> Option<u16> {
    let full = qualify(name);
    let state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    match registry {
        "minecraft:block" => state.block_names.get(full.as_ref()).copied(),
        "minecraft:item" => state.item_names.get(full.as_ref()).copied(),
        "minecraft:block_entity_type" => state.block_entity_names.get(full.as_ref()).copied(),
        _ => None,
    }
}

/// Dynamic reverse lookup for a registry name.
pub fn registry_name(registry: &str, id: u16) -> Option<&'static str> {
    match registry {
        "minecraft:block" => block_info(id).map(|info| info.name),
        "minecraft:item" => item_info(id).map(|info| info.name),
        "minecraft:block_entity_type" => block_entity_name(id),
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

/// Number of allocated dynamic block states.
pub fn dynamic_state_count() -> usize {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .states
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

/// Number of registered dynamic block entity types.
pub fn dynamic_block_entity_count() -> usize {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .block_entities
        .len()
}

/// Forgets every dynamic registration (tests only).
#[cfg(test)]
pub fn clear_for_tests() {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    *state = Dynamic::default();
}

/// Registers a dynamic block's Create stress metadata (impact per speed unit and capacity per
/// speed unit); `0.0` for both clears it. Stored apart from [`BlockInfo`] so the generated
/// built-in block table stays unchanged.
pub fn register_block_stress(name: &str, impact: f32, capacity: f32) {
    let full = qualify(name).into_owned();
    if full.is_empty() || !full.contains(':') || full.ends_with(':') {
        return;
    }
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    if impact == 0.0 && capacity == 0.0 {
        state.stress.remove(&full);
    } else {
        state.stress.insert(full, (impact, capacity));
    }
}

/// Create stress `(impact, capacity)` of a block; `(0.0, 0.0)` for built-in blocks and blocks
/// without registered stress metadata.
pub fn stress_of(block: BlockId) -> (f32, f32) {
    if block.0 < BLOCK_COUNT as u16 {
        return (0.0, 0.0);
    }
    let Some(info) = block_info(block.0) else {
        return (0.0, 0.0);
    };
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .stress
        .get(info.name)
        .copied()
        .unwrap_or((0.0, 0.0))
}

/// Stores the official NeoForge client registry id (from the bridge snapshot) for an internal
/// block state id; `wire_state` translates internal → client and `internal_state` the reverse.
pub fn set_wire_state(internal: u16, wire: u16) {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    state.wire_state.insert(internal, wire);
    state.state_from_wire.insert(wire, internal);
}

/// The id sent to clients for an internal block state id (identity when no remap is known).
pub fn wire_state(internal: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wire_state
        .get(&internal)
        .copied()
        .unwrap_or(internal)
}

/// The internal block state id for an id received from clients (identity when unknown).
pub fn internal_state(wire: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .state_from_wire
        .get(&wire)
        .copied()
        .unwrap_or(wire)
}

/// Stores the official NeoForge client item id for an internal item id.
pub fn set_wire_item(internal: u16, wire: u16) {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    state.wire_item.insert(internal, wire);
    state.item_from_wire.insert(wire, internal);
}

/// The id sent to clients for an internal item id (identity when no remap is known).
pub fn wire_item(internal: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wire_item
        .get(&internal)
        .copied()
        .unwrap_or(internal)
}

/// The internal item id for an id received from clients (identity when unknown).
pub fn internal_item(wire: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .item_from_wire
        .get(&wire)
        .copied()
        .unwrap_or(wire)
}

/// Stores the official NeoForge client block entity type id for an internal type id.
pub fn set_wire_block_entity(internal: u16, wire: u16) {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    state.wire_block_entity.insert(internal, wire);
    state.block_entity_from_wire.insert(wire, internal);
}

/// The id sent to clients for an internal block entity type id (identity when no remap).
pub fn wire_block_entity(internal: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wire_block_entity
        .get(&internal)
        .copied()
        .unwrap_or(internal)
}

/// The internal block entity type id for an id received from clients (identity when unknown).
pub fn internal_block_entity(wire: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .block_entity_from_wire
        .get(&wire)
        .copied()
        .unwrap_or(wire)
}

/// Stores the official NeoForge client menu type id for an internal menu type id.
pub fn set_wire_menu(internal: u16, wire: u16) {
    let mut state = dynamic().lock().unwrap_or_else(PoisonError::into_inner);
    state.wire_menu.insert(internal, wire);
    state.menu_from_wire.insert(wire, internal);
}

/// The id sent to clients for an internal menu type id (identity when no remap is known).
pub fn wire_menu(internal: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wire_menu
        .get(&internal)
        .copied()
        .unwrap_or(internal)
}

/// The internal menu type id for an id received from clients (identity when unknown).
pub fn internal_menu(wire: u16) -> u16 {
    dynamic()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .menu_from_wire
        .get(&wire)
        .copied()
        .unwrap_or(wire)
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

    /// Serializes tests that reset and fill the process-wide dynamic registry.
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn registers_blocks_and_items_in_dynamic_namespaces() {
        let _guard = lock();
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
        assert_eq!(state.light_dampening(), 0);
        assert!(!state.has(flags::CAN_OCCLUDE));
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

        // Create stress metadata (impact, capacity) registered for a dynamic block.
        assert_eq!(stress_of(first), (0.0, 0.0));
        register_block_stress("modtest:first_block", 0.5, 2.0);
        assert_eq!(stress_of(first), (0.5, 2.0));
        register_block_stress("modtest:first_block", 0.0, 0.0);
        assert_eq!(stress_of(first), (0.0, 0.0));
        assert_eq!(stress_of(BlockId(1)), (0.0, 0.0));

        // Official client registry remapping (identity without a mapping).
        assert_eq!(wire_state(40000), 40000);
        set_wire_state(40000, 27000);
        assert_eq!(wire_state(40000), 27000);
        assert_eq!(internal_state(27000), 40000);
        assert_eq!(internal_state(9999), 9999);
        set_wire_item(2000, 1500);
        assert_eq!(wire_item(2000), 1500);
        assert_eq!(internal_item(1500), 2000);
        set_wire_block_entity(200, 50);
        assert_eq!(wire_block_entity(200), 50);
        assert_eq!(internal_block_entity(50), 200);
        set_wire_menu(100, 30);
        assert_eq!(wire_menu(100), 30);
        assert_eq!(internal_menu(30), 100);

        // Built-in lookups stay untouched.
        assert_eq!(BlockId::by_name("minecraft:stone"), Some(BlockId(1)));
        assert_eq!(ItemId::by_name("minecraft:diamond").is_some(), true);
        clear_for_tests();
    }

    #[test]
    fn registers_properties_states_and_block_entity_types() {
        let _guard = lock();
        clear_for_tests();
        let props = vec![
            (
                "waterlogged".to_owned(),
                vec!["true".to_owned(), "false".to_owned()],
            ),
            (
                "axis".to_owned(),
                vec!["x".to_owned(), "y".to_owned(), "z".to_owned()],
            ),
            ("unknown_custom".to_owned(), vec!["a".to_owned()]),
        ];
        let defaults = vec![
            ("axis".to_owned(), "y".to_owned()),
            ("waterlogged".to_owned(), "false".to_owned()),
        ];
        let block = register_block_def(
            "modtest:prop_block",
            &props,
            &defaults,
            Some("modtest:kinetic"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let info = block.info();
        assert_eq!(info.state_count, 6, "axis (3) x waterlogged (2)");
        assert_eq!(info.properties.len(), 2);
        let default = block.default_state();
        assert_eq!(default.value_by_name("axis"), Some("y"));
        assert_eq!(default.value_by_name("waterlogged"), Some("false"));
        let with_axis = default
            .with_by_name("axis", "x")
            .unwrap_or_else(|| panic!("axis=x"));
        assert_eq!(with_axis.value_by_name("axis"), Some("x"));
        assert_eq!(with_axis.value_by_name("waterlogged"), Some("false"));
        assert_ne!(with_axis, default);
        assert_eq!(with_axis.block(), block);
        let text: Vec<(&str, &str)> = with_axis.properties().collect();
        assert_eq!(text, vec![("axis", "x"), ("waterlogged", "false")]);
        // A block without defaults starts at the first value of every property.
        let no_defaults = register_block_def("modtest:nodefault_block", &props, &[], None)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(no_defaults.default_state().value_by_name("axis"), Some("x"));
        assert_eq!(
            no_defaults.default_state().value_by_name("waterlogged"),
            Some("true")
        );

        let be_id = info.block_entity;
        assert_ne!(be_id, u16::MAX);
        assert_eq!(
            crate::registry::BLOCK_ENTITY_TYPE.name(be_id),
            Some("modtest:kinetic")
        );
        assert_eq!(
            crate::registry::BLOCK_ENTITY_TYPE.id("modtest:kinetic"),
            Some(be_id)
        );
        assert_eq!(block_entity_name(be_id), Some("modtest:kinetic"));
        assert_eq!(dynamic_block_entity_count(), 1);
        clear_for_tests();
    }
}
