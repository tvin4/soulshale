//! Create's mechanical saw in Soulshale's own Rust world: `create:mechanical_saw` (block entity
//! type `create:saw`).
//!
//! The saw is a directional kinetic block (`facing`, rotation axis from
//! `DirectionalAxisKineticBlock` with the default `axis_along_first=true`: a horizontal facing
//! turns around the facing axis with a shaft only on its back, a vertical facing turns around
//! axis X with shafts on both sides; stress impact 4). Its block entity stores Create's
//! `SawBlockEntity` NBT: `Inventory` (a 32-slot `ProcessingInventory`: `Items`, `Size`,
//! `ProcessingTime`, `RecipeTime`, `AppliedRecipe`), `RecipeIndex` and the transient
//! `PlayEvent` shown to the client. Only an upward-facing saw processes (`canProcess`):
//! items falling onto it enter slot 0 (one item at a time, `bulkCutting=false`) and
//! `start(stack)` picks a recipe from the matching `create:cutting` recipes and Vanilla
//! `stonecutting` recipes, setting `ProcessingTime = duration * max(1, count / 5)` (duration
//! 50 for stonecutting, the recipe's `processing_time` for cutting).
//!
//! While rotating, `ProcessingTime` drops by `clamp(|speed| / 24, 1, 128)` per tick; below 5
//! ticks the recipe is applied (each item of the input rolled/produced into results, merged
//! with `ItemHelper.addToList`, plus the input's crafting remainder) into slots 1.. and the
//! timer is set to 20 for the ejection phase. When it reaches 0 the results are inserted into
//! a depot in the saw's item movement direction (north for positive speed, south for negative:
//! `getItemMovementVec` with `axis_along_first=true`) or dropped as item entities, the
//! inventory is cleared and `ProcessingTime` returns to -1. An empty-hand use of an upward saw
//! takes all of its items (`SawBlock.useItemOn`).
//!
//! Not simulated yet: breaking blocks/trees in front of a horizontal saw
//! (`BlockBreakingKineticBlockEntity`/`TreeCutter`), saw damage to entities inside the blade,
//! filters, funnels/belt export (`DirectBeltInputBehaviour`, which we replace by depot insertion
//! and item entities), the `woodcutting` compat recipe type and package cutting.

use soulshale_base::{BlockPos, Vec3};
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::{ProcessingKind, ProcessingRecipe};
use soulshale_item::item::ItemStack;
use soulshale_item::item_nbt::stack_to_nbt;
use soulshale_nbt::{Compound, Tag};
use soulshale_world::entity::EntityId;

use crate::block::create_crusher::{
    ProcessingInventory, read_processing_inventory, write_processing_inventory,
};
use crate::block::create_machine::{crafting_remainder, max_stack_of};
use crate::block::create_press::{depot_insert, is_depot};
use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's mechanical saw block and block entity type names.
pub const SAW_BLOCK: &str = "create:mechanical_saw";
pub const SAW_BE: &str = "create:saw";

/// The saw's saved `SawBlockEntity` fields.
pub const INVENTORY_KEY: &str = "Inventory";
pub const RECIPE_INDEX_KEY: &str = "RecipeIndex";
pub const PLAY_EVENT_KEY: &str = "PlayEvent";

/// `ProcessingInventory` slots (`new ProcessingInventory(...)` uses 32).
const SLOTS: usize = 32;
/// `start`: stonecutting recipes cut for 50 ticks at speed 16.
const DEFAULT_DURATION: i32 = 50;
/// `tick`: remaining time below this applies the recipe, then counts 20 ticks down to ejection.
const APPLY_BELOW_TICKS: f32 = 5.0;
const EJECT_TICKS: f32 = 20.0;

/// Whether `block` is Create's mechanical saw.
#[inline]
pub fn is_saw(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == SAW_BLOCK)
}

/// Whether block entity type `kind` is Create's saw block entity.
#[inline]
pub fn is_saw_kind(kind: u16) -> bool {
    soulshale_data::dynamic::block_entity_name(kind) == Some(SAW_BE)
}

/// Initializes a freshly created saw block entity with Create's default fields (`Speed` is
/// seeded by [`kinetic::seed`]).
pub fn seed(entity: &mut DynamicBlockEntity) {
    if !is_saw_kind(entity.kind) {
        return;
    }
    if entity.data.get(INVENTORY_KEY).is_none() {
        let inventory = ProcessingInventory {
            items: vec![ItemStack::EMPTY; SLOTS],
            remaining: -1.0,
            recipe_time: 0.0,
            applied: false,
        };
        write_processing_inventory(&mut entity.data, &inventory);
    }
    if entity.data.get(RECIPE_INDEX_KEY).is_none() {
        entity.data.insert(RECIPE_INDEX_KEY, Tag::Int(0));
    }
}

fn int_of(data: &Compound, key: &str, default: i32) -> i32 {
    match data.get(key) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Byte(v)) => i32::from(*v),
        _ => default,
    }
}

/// A recipe the saw can apply to its input stack: a Create `create:cutting` processing recipe
/// or a Vanilla `stonecutting` recipe result.
#[derive(Clone, Debug)]
enum SawRecipe {
    Cutting(ProcessingRecipe),
    Stonecutting(ItemStack),
}

/// The recipes matching `stack` on the saw (`SawBlockEntity.getRecipes`): `create:cutting`
/// recipes and Vanilla stonecutting recipes whose first ingredient matches.
fn saw_recipes(level: &Level, stack: &ItemStack) -> Vec<SawRecipe> {
    if stack.is_empty() {
        return Vec::new();
    }
    let Some(data) = level.game_data() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for recipe in &data.recipes.create_processing {
        if recipe.kind == ProcessingKind::Cutting
            && !recipe.has_fluid
            && recipe.ingredients.len() == 1
            && recipe.ingredients[0].test(stack)
        {
            out.push(SawRecipe::Cutting(recipe.clone()));
        }
    }
    for recipe in &data.recipes.stonecutting {
        if recipe.ingredient.test(stack) {
            out.push(SawRecipe::Stonecutting(recipe.result.clone()));
        }
    }
    out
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

/// `SawBlockEntity.start`: picks the recipe for the input stack (cycling `RecipeIndex`), sets
/// the processing time (`duration * max(1, count / 5)`) and syncs. A stack with no recipe
/// counts 10 ticks down and leaves unchanged.
fn start_saw(level: &Level, inventory: &mut ProcessingInventory, recipe_index: &mut i32) {
    let input = inventory.items[0].clone();
    let recipes = saw_recipes(level, &input);
    if recipes.is_empty() {
        inventory.remaining = 10.0;
        inventory.recipe_time = 10.0;
        inventory.applied = false;
        return;
    }
    let count = i32::try_from(recipes.len()).unwrap_or(i32::MAX);
    *recipe_index = (*recipe_index + 1).rem_euclid(count.max(1));
    let index = usize::try_from(*recipe_index)
        .ok()
        .filter(|&i| i < recipes.len())
        .unwrap_or(0);
    let mut duration = DEFAULT_DURATION;
    if let SawRecipe::Cutting(recipe) = &recipes[index] {
        duration = recipe.processing_time;
    }
    let count_factor = 1.max(input.count / 5);
    let remaining = (duration * count_factor) as f32;
    inventory.remaining = remaining;
    inventory.recipe_time = remaining;
    inventory.applied = false;
}

/// `SawBlockEntity.applyRecipe`: produces the results of the selected recipe for every item of
/// the input stack into slots 1.. (slot 0 empty), adding the input's crafting remainder. When
/// no recipe matches the inventory is left untouched (the item drops back out later).
fn apply_saw_recipe(level: &mut Level, inventory: &mut ProcessingInventory, recipe_index: i32) {
    let input = inventory.items[0].clone();
    let recipes = saw_recipes(level, &input);
    if recipes.is_empty() {
        return;
    }
    let index = usize::try_from(recipe_index)
        .ok()
        .filter(|&i| i < recipes.len())
        .unwrap_or(0);
    let recipe = recipes[index].clone();
    let mut results: Vec<ItemStack> = Vec::new();
    for _ in 0..input.count.max(0) {
        match &recipe {
            SawRecipe::Cutting(recipe) => {
                for stack in recipe.roll_results(level.random()) {
                    add_to_list(&mut results, stack);
                }
            }
            SawRecipe::Stonecutting(result) => add_to_list(&mut results, result.clone()),
        }
    }
    if let Some(remainder) = crafting_remainder(&input) {
        add_to_list(&mut results, remainder);
    }
    for slot in inventory.items.iter_mut() {
        *slot = ItemStack::EMPTY;
    }
    for (index, stack) in results.into_iter().enumerate() {
        let slot = index + 1;
        if slot >= inventory.items.len() {
            break;
        }
        inventory.items[slot] = stack;
    }
}

/// Writes the saw's processing inventory and recipe index; an `Apply` sync carries the
/// transient `PlayEvent` stack like `SawBlockEntity.write(sync=true)`.
fn write_saw_state(
    level: &mut Level,
    pos: BlockPos,
    inventory: &ProcessingInventory,
    recipe_index: i32,
    play_event: Option<&ItemStack>,
) {
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_processing_inventory(&mut entity.data, inventory);
        entity.data.insert(RECIPE_INDEX_KEY, Tag::Int(recipe_index));
        if let Some(event) = play_event.filter(|stack| !stack.is_empty()) {
            entity
                .data
                .insert(PLAY_EVENT_KEY, Tag::Compound(stack_to_nbt(event)));
        }
    }
}

/// Sends a saw block entity update and clears the transient `PlayEvent`.
fn send_saw_update(level: &mut Level, pos: BlockPos) {
    level.send_block_entity_updated(pos);
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.data.remove(PLAY_EVENT_KEY);
    }
}

/// One tick of the mechanical saw (`SawBlockEntity.tick` server side), called after the
/// kinetic network update of the saw.
pub fn tick_saw(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_saw(state.block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    if !is_saw_kind(entity.kind) {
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
    // `canProcess`: only an upward-facing saw cuts its inserted item (`start` is a no-op
    // otherwise, but the timer of an already-started cut still runs in Create).
    if state.value_by_name("facing") != Some("up") {
        return;
    }
    let mut inventory = read_processing_inventory(&entity.data);
    let mut recipe_index = int_of(&entity.data, RECIPE_INDEX_KEY, 0);

    if inventory.remaining == -1.0 {
        if !inventory.items[0].is_empty() && !inventory.applied {
            start_saw(level, &mut inventory, &mut recipe_index);
            write_saw_state(level, pos, &inventory, recipe_index, None);
            send_saw_update(level, pos);
        }
        return;
    }

    let step = (effective_speed.abs() / 24.0).clamp(1.0, 128.0);
    inventory.remaining -= step;
    if inventory.remaining < APPLY_BELOW_TICKS && !inventory.applied {
        let play_event = inventory.items[0].clone();
        apply_saw_recipe(level, &mut inventory, recipe_index);
        inventory.applied = true;
        inventory.recipe_time = EJECT_TICKS;
        inventory.remaining = EJECT_TICKS;
        write_saw_state(level, pos, &inventory, recipe_index, Some(&play_event));
        send_saw_update(level, pos);
        return;
    }
    if inventory.remaining > 0.0 {
        write_saw_state(level, pos, &inventory, recipe_index, None);
        return;
    }

    // Timer elapsed: hand results to a depot in the item movement direction or eject them.
    inventory.remaining = 0.0;
    let z_dir: i32 = if effective_speed < 0.0 { 1 } else { -1 };
    let target = BlockPos::new(pos.x, pos.y, pos.z + z_dir);
    let stacks: Vec<ItemStack> = inventory
        .items
        .iter()
        .filter(|stack| !stack.is_empty())
        .cloned()
        .collect();
    for slot in inventory.items.iter_mut() {
        *slot = ItemStack::EMPTY;
    }
    for stack in stacks {
        let mut leftover = stack;
        if is_depot(level.block(target).block()) {
            leftover = depot_insert(level, target, leftover);
        }
        if !leftover.is_empty() {
            let at = Vec3::new(
                f64::from(pos.x) + 0.5,
                f64::from(pos.y) + 0.5,
                f64::from(pos.z) + 0.5 + f64::from(z_dir) * 0.6,
            );
            crate::block::drops::spawn_item_moving(level, at, leftover, None, 10, None);
        }
    }
    inventory.remaining = -1.0;
    inventory.recipe_time = 0.0;
    inventory.applied = false;
    write_saw_state(level, pos, &inventory, recipe_index, None);
    send_saw_update(level, pos);
}

/// `SawBlock.updateEntityAfterFallOn` / `SawBlockEntity.insertItem`: an item entity landing on an
/// upward-facing saw with rotation takes up to one item into slot 0 (`bulkCutting=false` slot
/// limit) and starts cutting it. The entity keeps the rest of a larger stack.
pub fn on_item_fall(level: &mut Level, item: EntityId, landing: BlockPos) -> bool {
    let Some(entity_stack) = level.entities.item(item).map(|data| (*data.stack).clone()) else {
        return false;
    };
    if entity_stack.is_empty() {
        return false;
    }
    let mut target = None;
    for pos in [BlockPos::new(landing.x, landing.y + 1, landing.z), landing] {
        if !level.is_loaded(pos) {
            continue;
        }
        let state = level.block(pos);
        if is_saw(state.block()) && state.value_by_name("facing") == Some("up") {
            target = Some(pos);
            break;
        }
    }
    let Some(pos) = target else {
        return false;
    };
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return false;
    };
    if !is_saw_kind(entity.kind) {
        return false;
    }
    let overstressed = matches!(
        entity.data.get(kinetic::OVERSTRESSED_KEY),
        Some(Tag::Byte(value)) if *value != 0
    );
    if overstressed || kinetic::speed_of(&entity.data) == 0.0 {
        return false;
    }
    let mut inventory = read_processing_inventory(&entity.data);
    if inventory.items.iter().any(|stack| !stack.is_empty()) {
        return false;
    }
    let mut recipe_index = int_of(&entity.data, RECIPE_INDEX_KEY, 0);
    let mut placed = entity_stack.clone();
    placed.count = 1;
    inventory.items[0] = placed;
    // ProcessingInventory.insertItem's callback is `SawBlockEntity::start`.
    start_saw(level, &mut inventory, &mut recipe_index);
    write_saw_state(level, pos, &inventory, recipe_index, None);
    send_saw_update(level, pos);
    let remaining = entity_stack.count - 1;
    if remaining <= 0 {
        level
            .entities
            .despawn_for(item, crate::gameplay_actions::remove_cause::DISCARD);
    } else if let Some(data) = level.entities.item_mut(item) {
        data.stack.shrink(1);
    }
    true
}

/// `SawBlock.useItemOn` with an empty hand on an upward saw: takes every item of the saw's
/// processing inventory and clears it.
pub fn take_all(level: &mut Level, pos: BlockPos, state: BlockState) -> Vec<ItemStack> {
    if !is_saw(state.block()) || state.value_by_name("facing") != Some("up") {
        return Vec::new();
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return Vec::new();
    };
    if !is_saw_kind(entity.kind) {
        return Vec::new();
    }
    let mut inventory = read_processing_inventory(&entity.data);
    let taken: Vec<ItemStack> = inventory
        .items
        .iter()
        .filter(|stack| !stack.is_empty())
        .cloned()
        .collect();
    if taken.is_empty() {
        return taken;
    }
    for slot in inventory.items.iter_mut() {
        *slot = ItemStack::EMPTY;
    }
    inventory.remaining = -1.0;
    inventory.recipe_time = 0.0;
    inventory.applied = false;
    let recipe_index = int_of(&entity.data, RECIPE_INDEX_KEY, 0);
    write_saw_state(level, pos, &inventory, recipe_index, None);
    send_saw_update(level, pos);
    taken
}
