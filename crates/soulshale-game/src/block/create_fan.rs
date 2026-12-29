//! Create's encased fan in Soulshale's own Rust world: `create:encased_fan` (block entity type
//! `create:encased_fan`).
//!
//! The fan is a directional kinetic block (`facing`, rotation axis = facing axis with its
//! shaft only on the back face, stress impact 2) with no saved fields besides Create's kinetic
//! `Speed`/`Source`. When rotating it blows an air current along `facing` up to
//! `lerp(clamp(|speed| / 256, 0, 1), 3, 20)` blocks (`IAirCurrentSource.getMaxDistance`); the
//! current passes through air, fluids, fire/campfires, blaze burners, depots and basins and
//! stops at other blocks. Catalyst blocks along the current choose the bulk fan processing
//! type: water (`minecraft:water`, or a water fluid state) gives `create:splashing`, soul fire
//! / soul campfire / `create:lit_blaze_burner` give `create:haunting` (the
//! `fan_processing_catalysts/*` tags' core members; custom tag entries are not read yet).
//!
//! The current applies its type to the two supported targets inside it:
//!
//! - a depot's `HeldItem`: Create's `TransportedItemStack` fields `FanProcessingType` and
//!   `FanProcessingTime` are stored in the `HeldItem` compound. A new type starts the timer at
//!   `1 + 150 * ((count - 1) / 16 + 1)` (`fanProcessingTime` default 150) or -1 when the
//!   stack has no `create:splashing`/`create:haunting` recipe (`FanProcessingType.canProcess`);
//!   it ticks down one per tick, then the recipe is applied to the whole stack
//!   (`RecipeApplier.applyRecipeOn`: one roll per item, results merged with `addToList`, plus
//!   the input's crafting remainder): the first result becomes the depot's held item and the
//!   rest go into its `OutputBuffer`, or the depot is emptied when no result remains.
//! - item entities in the current column: Create's persistent `CreateData.Processing.{Type,
//!   Time}` lives in the entity's `data` custom compound (`EntityExtra.data`); when the timer
//!   runs out the item entity's stack becomes the first result and the remaining results are
//!   spawned as new item entities at its position.
//!
//! The air current does not push entities or items (no `AirCurrent` motion, blasting/smoking
//! catalyst types, fan catalysts on belts or basins, or fan particle/sound network hooks).

use soulshale_base::{BlockPos, Vec3};
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::{ProcessingKind, ProcessingRecipe};
use soulshale_item::item::ItemStack;
use soulshale_nbt::{Compound, Tag};
use soulshale_world::entity::EntityId;

use crate::block::create_machine::{
    crafting_remainder, insert_stacked, max_stack_of, read_inventory, write_inventory,
};
use crate::block::create_press::{
    DEPOT_OUTPUT_SLOTS, OUTPUT_BUFFER_KEY, held_angle, is_depot, read_held_item, write_held_item,
};
use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's encased fan block and block entity type names.
pub const FAN_BLOCK: &str = "create:encased_fan";
pub const FAN_BE: &str = "create:encased_fan";

/// `CKinetics` defaults: `fanRotationArgmax`, `fanPushDistance`, `fanProcessingTime`.
const FAN_ROTATION_ARGMAX: f64 = 256.0;
const FAN_PUSH_DISTANCE: f64 = 20.0;
const FAN_PROCESSING_TIME: i32 = 150;

/// Fan processing fields of a depot's `TransportedItemStack` (`HeldItem`) and of an item
/// entity's `CreateData.Processing` compound.
pub const FAN_TYPE_KEY: &str = "FanProcessingType";
pub const FAN_TIME_KEY: &str = "FanProcessingTime";
const CREATE_DATA_KEY: &str = "CreateData";
const PROCESSING_KEY: &str = "Processing";
const TYPE_KEY: &str = "Type";
const TIME_KEY: &str = "Time";

/// The bulk fan processing types simulated natively.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FanType {
    Splashing,
    Haunting,
}

impl FanType {
    /// The Create fan processing type id stored in NBT (`FanProcessingType.Type`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Splashing => "create:splashing",
            Self::Haunting => "create:haunting",
        }
    }

    /// The matching Create processing recipe kind.
    pub fn processing_kind(self) -> ProcessingKind {
        match self {
            Self::Splashing => ProcessingKind::Splashing,
            Self::Haunting => ProcessingKind::Haunting,
        }
    }
}

/// Whether `block` is Create's encased fan.
#[inline]
pub fn is_fan(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == FAN_BLOCK)
}

/// Whether block entity type `kind` is Create's encased fan.
#[inline]
pub fn is_fan_kind(kind: u16) -> bool {
    soulshale_data::dynamic::block_entity_name(kind) == Some(FAN_BE)
}

/// The fan has no saved fields beyond the kinetic `Speed`/`Source` seeded by
/// [`kinetic::seed`].
pub fn seed(_entity: &mut DynamicBlockEntity) {}

fn facing_offset(state: BlockState) -> Option<(i32, i32, i32)> {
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

/// `IAirCurrentSource.getMaxDistance`: `lerp(clamp(|speed| / 256, 0, 1), 3, 20)`.
fn max_distance(speed: f32) -> f64 {
    let factor = (f64::from(speed.abs()) / FAN_ROTATION_ARGMAX).clamp(0.0, 1.0);
    3.0 + (FAN_PUSH_DISTANCE - 3.0) * factor
}

/// The catalyst type at `pos` (`FanProcessingType.getAt` for the two types implemented here).
fn catalyst_at(level: &Level, pos: BlockPos) -> Option<FanType> {
    let block = level.block(pos);
    if !level.is_loaded(pos) {
        return None;
    }
    match block.block().name() {
        "minecraft:soul_fire" | "minecraft:soul_campfire" | "create:lit_blaze_burner" => {
            return Some(FanType::Haunting);
        }
        "minecraft:water" => return Some(FanType::Splashing),
        _ => {}
    }
    let fluid = level.fluid(pos);
    if !fluid.is_empty()
        && Some(fluid.info().fluid)
            == soulshale_data::registry::FLUID.id(soulshale_data::names::fluid::WATER)
    {
        return Some(FanType::Splashing);
    }
    None
}

/// Whether the air current passes through the block at `pos` (air, fluids, fire/campfires,
/// blaze burners, depots and basins; the core members of Create's `fan_transparent` and
/// catalyst tags).
fn air_passes(level: &Level, pos: BlockPos) -> bool {
    let state = level.block(pos);
    if state.is_air() {
        return true;
    }
    matches!(
        state.block().name(),
        "minecraft:water"
            | "minecraft:flowing_water"
            | "minecraft:lava"
            | "minecraft:flowing_lava"
            | "minecraft:fire"
            | "minecraft:soul_fire"
            | "minecraft:campfire"
            | "minecraft:soul_campfire"
            | "create:depot"
            | "create:basin"
            | "create:blaze_burner"
            | "create:lit_blaze_burner"
    )
}

/// The Create processing recipe of `kind` matching `stack`.
fn fan_recipe(level: &Level, kind: FanType, stack: &ItemStack) -> Option<ProcessingRecipe> {
    if stack.is_empty() {
        return None;
    }
    level
        .game_data()
        .and_then(|data| data.recipes.find_processing(kind.processing_kind(), stack))
        .cloned()
}

/// `ItemHelper.addToList`: merges `stack` into a matching result stack up to its max stack size,
/// else appends it.
fn add_to_list(list: &mut Vec<ItemStack>, mut stack: ItemStack) {
    if stack.is_empty() {
        return;
    }
    let limit = max_stack_of(&stack);
    for existing in list.iter_mut() {
        if !existing.same_item_same_components(&stack) {
            continue;
        }
        let space = limit - existing.count;
        if space <= 0 {
            continue;
        }
        let moved = stack.count.min(space);
        existing.count += moved;
        stack.shrink(moved);
        if stack.is_empty() {
            return;
        }
    }
    list.push(stack);
}

/// `RecipeApplier.applyRecipeOn(level, stack, recipe, true)`: rolls the results once per item
/// of `stack` (merged with `addToList`) and adds the stack's crafting remainder once.
fn apply_recipe_whole_stack(
    level: &mut Level,
    stack: &ItemStack,
    recipe: &ProcessingRecipe,
) -> Vec<ItemStack> {
    let mut out = Vec::new();
    for _ in 0..stack.count.max(0) {
        for result in recipe.roll_results(level.random()) {
            add_to_list(&mut out, result);
        }
    }
    if let Some(remainder) = crafting_remainder(stack) {
        add_to_list(&mut out, remainder);
    }
    out
}

/// `1 + fanProcessingTime * ((count - 1) / 16 + 1)`.
fn initial_processing_time(stack: &ItemStack) -> i32 {
    let groups = ((stack.count.max(1) - 1) / 16) + 1;
    1 + FAN_PROCESSING_TIME * groups
}

/// Reads `FanProcessingType`/`FanProcessingTime` from a depot's `HeldItem` compound.
fn read_depot_fan(data: &Compound) -> (Option<String>, i32) {
    let Some(Tag::Compound(held)) = data.get("HeldItem") else {
        return (None, 0);
    };
    let fan_type = held
        .get(FAN_TYPE_KEY)
        .and_then(Tag::as_str)
        .map(str::to_owned);
    let time = match held.get(FAN_TIME_KEY) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Short(v)) => i32::from(*v),
        _ => 0,
    };
    (fan_type, time)
}

/// Writes `FanProcessingType`/`FanProcessingTime` into a depot's `HeldItem` compound.
fn write_depot_fan(data: &mut Compound, fan_type: Option<&str>, time: i32) {
    let Some(Tag::Compound(held)) = data.get("HeldItem") else {
        return;
    };
    let mut held = held.clone();
    match fan_type {
        Some(fan_type) => {
            held.insert(FAN_TYPE_KEY, Tag::String(fan_type.to_owned()));
            held.insert(FAN_TIME_KEY, Tag::Int(time));
        }
        None => {
            held.remove(FAN_TYPE_KEY);
            held.remove(FAN_TIME_KEY);
        }
    }
    data.insert("HeldItem", Tag::Compound(held));
}

/// Applies bulk fan processing of `kind` to the item held on the depot at `pos`
/// (`FanProcessing.applyProcessing(TransportedItemStack, type, …)`).
fn process_depot(level: &mut Level, pos: BlockPos, kind: FanType) {
    if !is_depot(level.block(pos).block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(depot)) = level.block_entity(pos) else {
        return;
    };
    let Some(held) = read_held_item(&depot.data) else {
        return;
    };
    let angle = held_angle(&depot.data);
    let (stored_type, mut time) = read_depot_fan(&depot.data);
    let mut buffer = read_inventory(&depot.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
    if stored_type.as_deref() != Some(kind.id()) {
        let time = if fan_recipe(level, kind, &held).is_some() {
            initial_processing_time(&held)
        } else {
            -1
        };
        if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
            write_depot_fan(&mut depot.data, Some(kind.id()), time);
        }
        level.send_block_entity_updated(pos);
        return;
    }
    if time == -1 {
        return;
    }
    time -= 1;
    if time > 0 {
        if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
            write_depot_fan(&mut depot.data, Some(kind.id()), time);
        }
        return;
    }
    let Some(recipe) = fan_recipe(level, kind, &held) else {
        return;
    };
    let results = apply_recipe_whole_stack(level, &held, &recipe);
    let mut results = results.into_iter();
    let first = results.next().filter(|stack| !stack.is_empty());
    for extra in results {
        insert_stacked(&mut buffer, extra);
    }
    if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
        write_held_item(&mut depot.data, first.as_ref(), 0.5, angle);
        write_inventory(&mut depot.data, OUTPUT_BUFFER_KEY, &buffer);
    }
    level.send_block_entity_updated(pos);
}

/// Reads the item entity's `CreateData.Processing.{Type,Time}` from its custom data.
fn read_entity_processing(data: &Compound) -> (Option<String>, i32) {
    let Some(Tag::Compound(create_data)) = data.get(CREATE_DATA_KEY) else {
        return (None, 0);
    };
    let Some(Tag::Compound(processing)) = create_data.get(PROCESSING_KEY) else {
        return (None, 0);
    };
    let fan_type = processing
        .get(TYPE_KEY)
        .and_then(Tag::as_str)
        .map(str::to_owned);
    let time = match processing.get(TIME_KEY) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Short(v)) => i32::from(*v),
        _ => 0,
    };
    (fan_type, time)
}

/// Writes `CreateData.Processing.{Type,Time}` into custom data; `None` removes `Processing`.
fn write_entity_processing(data: &mut Compound, fan_type: Option<&str>, time: i32) {
    let mut create_data = match data.get(CREATE_DATA_KEY) {
        Some(Tag::Compound(c)) => c.clone(),
        _ => Compound::new(),
    };
    match fan_type {
        Some(fan_type) => {
            let mut processing = match create_data.get(PROCESSING_KEY) {
                Some(Tag::Compound(c)) => c.clone(),
                _ => Compound::new(),
            };
            processing.insert(TYPE_KEY, Tag::String(fan_type.to_owned()));
            processing.insert(TIME_KEY, Tag::Int(time));
            create_data.insert(PROCESSING_KEY, Tag::Compound(processing));
        }
        None => {
            create_data.remove(PROCESSING_KEY);
        }
    }
    if create_data.is_empty() {
        data.remove(CREATE_DATA_KEY);
    } else {
        data.insert(CREATE_DATA_KEY, Tag::Compound(create_data));
    }
}

fn set_entity_custom_data(level: &mut Level, id: EntityId, data: Compound) {
    let mut extra = level.entities.extra(id).cloned().unwrap_or_default();
    extra.data = (!data.is_empty()).then_some(data);
    level.entities.set_extra(id, extra);
}

/// Applies bulk fan processing of `kind` to one item entity in the air current
/// (`FanProcessing.applyProcessing(ItemEntity, type)`).
fn process_item_entity(level: &mut Level, id: EntityId, kind: FanType) {
    let Some(stack) = level.entities.item(id).map(|data| (*data.stack).clone()) else {
        return;
    };
    if stack.is_empty() {
        return;
    }
    let mut custom = level
        .entities
        .extra(id)
        .and_then(|extra| extra.data.clone())
        .unwrap_or_default();
    let (stored_type, mut time) = read_entity_processing(&custom);
    if stored_type.as_deref() != Some(kind.id()) {
        let time = if fan_recipe(level, kind, &stack).is_some() {
            initial_processing_time(&stack)
        } else {
            -1
        };
        write_entity_processing(&mut custom, Some(kind.id()), time);
        set_entity_custom_data(level, id, custom);
        return;
    }
    if time == -1 {
        return;
    }
    time -= 1;
    if time > 0 {
        write_entity_processing(&mut custom, Some(kind.id()), time);
        set_entity_custom_data(level, id, custom);
        return;
    }
    let Some(recipe) = fan_recipe(level, kind, &stack) else {
        return;
    };
    let results = apply_recipe_whole_stack(level, &stack, &recipe);
    write_entity_processing(&mut custom, None, 0);
    set_entity_custom_data(level, id, custom);
    let Some(pos) = level.entities.store.get(id).map(|core| core.pos()) else {
        return;
    };
    let mut results = results.into_iter();
    match results.next().filter(|stack| !stack.is_empty()) {
        Some(first) => {
            if let Some(data) = level.entities.item_mut(id) {
                *data.stack = first;
            }
        }
        None => {
            level
                .entities
                .despawn_for(id, crate::gameplay_actions::remove_cause::DISCARD);
        }
    }
    for extra in results {
        if !extra.is_empty() {
            crate::block::drops::spawn_item_moving(level, pos, extra, None, 0, None);
        }
    }
}

/// One tick of the encased fan (`EncasedFanBlockEntity.tick` + `AirCurrent`), called after the
/// kinetic network update of the fan: scans the air current along `facing`, tracks the
/// catalyst type per block distance and runs the bulk processing on depots and item entities
/// inside the current.
pub fn tick_fan(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_fan(state.block()) {
        return;
    }
    let Some(facing) = facing_offset(state) else {
        return;
    };
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    if !is_fan_kind(entity.kind) {
        return;
    }
    let speed = kinetic::speed_of(&entity.data);
    let overstressed = matches!(
        entity.data.get(kinetic::OVERSTRESSED_KEY),
        Some(Tag::Byte(value)) if *value != 0
    );
    let effective_speed = if overstressed { 0.0 } else { speed };
    if effective_speed == 0.0 {
        return;
    }
    let limit_i = max_distance(effective_speed).ceil();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a small positive block distance"
    )]
    let limit = (limit_i as i32).clamp(1, 64);
    let mut types: Vec<Option<FanType>> = vec![None; usize::try_from(limit + 1).unwrap_or(0)];
    let mut current_type: Option<FanType> = None;
    for offset in 1..=limit {
        let p = BlockPos::new(
            pos.x + facing.0 * offset,
            pos.y + facing.1 * offset,
            pos.z + facing.2 * offset,
        );
        if !level.is_loaded(p) {
            break;
        }
        if let Some(catalyst) = catalyst_at(level, p) {
            current_type = Some(catalyst);
        }
        if let Some(slot) = types.get_mut(usize::try_from(offset).unwrap_or(0)) {
            *slot = current_type;
        }
        if let Some(kind) = current_type {
            process_depot(level, p, kind);
        }
        if !air_passes(level, p) {
            break;
        }
    }

    // Item entities inside the current column: project their position onto the flow axis.
    let ids: Vec<EntityId> = level.entities.all_items().map(|(id, _)| id).collect();
    let center = Vec3::new(
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 0.5,
        f64::from(pos.z) + 0.5,
    );
    let dir = (
        f64::from(facing.0),
        f64::from(facing.1),
        f64::from(facing.2),
    );
    for id in ids {
        let Some(core) = level.entities.store.get(id) else {
            continue;
        };
        let p = core.pos();
        let rel = (p.x - center.x, p.y - center.y, p.z - center.z);
        let along = rel.0 * dir.0 + rel.1 * dir.1 + rel.2 * dir.2;
        if along <= 0.5 || along > f64::from(limit) + 0.5 {
            continue;
        }
        let lateral = (
            rel.0 - dir.0 * along,
            rel.1 - dir.1 * along,
            rel.2 - dir.2 * along,
        );
        if lateral.0 * lateral.0 + lateral.1 * lateral.1 + lateral.2 * lateral.2 > 0.75 * 0.75 {
            continue;
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a small positive block distance"
        )]
        let offset = along.round().clamp(1.0, f64::from(limit)) as usize;
        let Some(Some(kind)) = types.get(offset).copied() else {
            continue;
        };
        process_item_entity(level, id, kind);
    }
}
