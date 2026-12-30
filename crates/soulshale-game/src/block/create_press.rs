//! Create's mechanical press, depot and basin in Soulshale's own Rust world:
//! `create:mechanical_press` (`create:mechanical_press` block entity), `create:depot`
//! (`create:depot`) and `create:basin` (`create:basin`).
//!
//! The block entities keep Create's saved fields so unmodified Create clients render the
//! blocks and their contents:
//!
//! - the mechanical press stores its kinetic fields (`Speed`, `Source`, ...) and its
//!   `PressingBehaviour` state (`Running`, `Mode` 0 world / 1 belt-depot / 2 basin, `Finished`,
//!   `Ticks`). Driven through its shaft (along `facing`'s axis) it runs Create's press cycle:
//!   while `Ticks` goes from 0 through 120 to 240 at `lerp(clamp(|speed| / 512, 0, 1), 1, 60)`
//!   ticks per tick it applies the recipe at 120. In world mode it presses item entities in the
//!   block below with a `create:pressing` recipe; over a depot (two blocks below) it presses
//!   the depot's held item (`HeldItem`, a `TransportedItemStack` compound); over a basin (two
//!   blocks below) it compacts the basin's input inventory with a `create:compacting` recipe
//!   into its output inventory.
//! - the depot stores `HeldItem` (the item shown on it) and `OutputBuffer` (`ItemStackHandler`
//!   of 8 slots); using its top face with a stack swaps the held item and picks up the buffer,
//!   an empty-hand use picks up the held item, and item entities landing on it settle on the
//!   empty depot.
//! - the basin stores `InputItems` and `OutputItems` (`ItemStackHandler`, 9 slots each); items
//!   landing in it join `InputItems`, and an empty-hand use takes every item out.
//!
//! Recipes come from the server's game data (`create:pressing` for the depot and world modes,
//! `create:compacting` for the basin; recipes with fluid ingredients never match yet). A basin
//! whose output inventory has no room for the results does not consume the ingredients; a
//! depot's `OutputBuffer` overflow is ignored like the millstone's full output.

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::{Crafting, HeatLevel, ProcessingKind, ProcessingRecipe};
use soulshale_item::item::ItemStack;
use soulshale_item::item_nbt::{stack_from_nbt, stack_to_nbt};
use soulshale_nbt::{Compound, List, Tag};
use soulshale_world::entity::{EntityFlags, EntityId};

use crate::block::create_machine::{
    crafting_remainder, insert_stacked, insert_stacked_upto, read_inventory, write_inventory,
};
use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's block entity type names.
pub const PRESS: &str = "create:mechanical_press";
pub const DEPOT: &str = "create:depot";
pub const BASIN: &str = "create:basin";

/// The press's `PressingBehaviour` fields.
pub const RUNNING_KEY: &str = "Running";
pub const MODE_KEY: &str = "Mode";
pub const FINISHED_KEY: &str = "Finished";
pub const TICKS_KEY: &str = "Ticks";
pub const PARTICLE_ITEMS_KEY: &str = "ParticleItems";

/// The depot's saved fields.
pub const HELD_ITEM_KEY: &str = "HeldItem";
pub const OUTPUT_BUFFER_KEY: &str = "OutputBuffer";

/// The basin's saved fields.
pub const INPUT_ITEMS_KEY: &str = "InputItems";
pub const OUTPUT_ITEMS_KEY: &str = "OutputItems";

/// `PressingBehaviour.Mode` ordinals.
const MODE_WORLD: i32 = 0;
const MODE_BELT: i32 = 1;
const MODE_BASIN: i32 = 2;

/// `PressingBehaviour.runningTicks` where the press applies its recipe and where the head is
/// fully extended.
const APPLY_TICKS: i32 = 120;
const FINISH_TICKS: i32 = 240;

/// `new ItemStackHandler(8)` of `DepotBehaviour.processingOutputBuffer`.
pub(crate) const DEPOT_OUTPUT_SLOTS: usize = 8;
/// `new BasinInventory(9, this)` / `new BasinInventory(9, this).forbidInsertion()`.
const BASIN_SLOTS: usize = 9;

/// Whether `block` is Create's mechanical press.
#[inline]
pub fn is_press(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == PRESS)
}

/// Whether `block` is Create's depot.
#[inline]
pub fn is_depot(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == DEPOT)
}

/// Whether `block` is Create's basin.
#[inline]
pub fn is_basin(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == BASIN)
}

/// Initializes a freshly created press block entity with Create's default `PressingBehaviour`
/// state (`Speed` is seeded by [`kinetic::seed`]).
pub fn seed(entity: &mut DynamicBlockEntity) {
    if soulshale_data::dynamic::block_entity_name(entity.kind) != Some(PRESS) {
        return;
    }
    for (key, value) in [
        (RUNNING_KEY, Tag::Byte(0)),
        (MODE_KEY, Tag::Int(MODE_WORLD)),
        (FINISHED_KEY, Tag::Byte(0)),
        (TICKS_KEY, Tag::Int(0)),
    ] {
        if entity.data.get(key).is_none() {
            entity.data.insert(key, value);
        }
    }
}

fn int_of(data: &Compound, key: &str) -> i32 {
    match data.get(key) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Byte(v)) => i32::from(*v),
        Some(Tag::Long(v)) => i32::try_from(*v).unwrap_or(i32::MAX),
        _ => 0,
    }
}

fn bool_of(data: &Compound, key: &str) -> bool {
    match data.get(key) {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        _ => false,
    }
}

/// Writes the press's `PressingBehaviour` state fields.
fn write_press_state(data: &mut Compound, running: bool, mode: i32, finished: bool, ticks: i32) {
    data.insert(RUNNING_KEY, Tag::Byte(i8::from(running)));
    data.insert(MODE_KEY, Tag::Int(mode));
    data.insert(FINISHED_KEY, Tag::Byte(i8::from(finished)));
    data.insert(TICKS_KEY, Tag::Int(ticks));
}

fn clear_particle_items(data: &mut Compound) {
    data.remove(PARTICLE_ITEMS_KEY);
}

/// Sends a block entity update for the press, attaching Create's `ParticleItems` when the
/// press just applied a recipe (as `PressingBehaviour.write(sync=true)` does before clearing
/// the list).
fn send_press_update(level: &mut Level, pos: BlockPos, particles: &[ItemStack]) {
    if !particles.is_empty()
        && let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos)
    {
        let entries: Vec<Tag> = particles
            .iter()
            .filter(|stack| !stack.is_empty())
            .map(|stack| Tag::Compound(stack_to_nbt(stack)))
            .collect();
        entity
            .data
            .insert(PARTICLE_ITEMS_KEY, Tag::List(List(entries)));
    }
    level.send_block_entity_updated(pos);
    if !particles.is_empty()
        && let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos)
    {
        clear_particle_items(&mut entity.data);
    }
}

/// Reads the depot's `HeldItem` (`TransportedItemStack` NBT: an `Item` stack compound and the
/// belt fields).
pub(crate) fn read_held_item(data: &Compound) -> Option<ItemStack> {
    let Some(Tag::Compound(held)) = data.get(HELD_ITEM_KEY) else {
        return None;
    };
    let Some(Tag::Compound(item)) = held.get("Item") else {
        return None;
    };
    let stack = stack_from_nbt(item);
    (!stack.is_empty()).then_some(stack)
}

/// Writes the depot's `HeldItem` in Create's `TransportedItemStack.serializeNBT` format.
pub(crate) fn write_held_item(
    data: &mut Compound,
    stack: Option<&ItemStack>,
    belt_pos: f32,
    angle: i32,
) {
    let Some(stack) = stack.filter(|stack| !stack.is_empty()) else {
        data.remove(HELD_ITEM_KEY);
        return;
    };
    let mut held = Compound::new();
    held.insert("Item", Tag::Compound(stack_to_nbt(stack)));
    held.insert("Pos", Tag::Float(belt_pos));
    held.insert("PrevPos", Tag::Float(belt_pos));
    held.insert("Offset", Tag::Float(0.0));
    held.insert("PrevOffset", Tag::Float(0.0));
    held.insert("InSegment", Tag::Int(0));
    held.insert("Angle", Tag::Int(angle));
    // `Direction.UP.get3DDataValue()`: the constructor's default `insertedFrom`.
    held.insert("InDirection", Tag::Int(1));
    data.insert(HELD_ITEM_KEY, Tag::Compound(held));
}

/// The held item's stored `Angle` (kept across a press so the result does not spin), default 0.
pub(crate) fn held_angle(data: &Compound) -> i32 {
    match data.get(HELD_ITEM_KEY) {
        Some(Tag::Compound(held)) => match held.get("Angle") {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        },
        _ => 0,
    }
}

/// `PressingBehaviour.getRunningTickSpeed`: `(int) lerp(clamp(|speed| / 512, 0, 1), 1, 60)`
/// (0 at a standstill).
fn running_tick_speed(speed: f32) -> i32 {
    if speed == 0.0 {
        return 0;
    }
    let factor = (speed.abs() / 512.0).clamp(0.0, 1.0);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java's float to int cast truncates"
    )]
    let ticks = (1.0 + (60.0 - 1.0) * factor) as i32;
    ticks
}

/// The first `create:pressing` recipe matching `stack` (cloned so the level can be mutated).
fn pressing_recipe(level: &Level, stack: &ItemStack) -> Option<ProcessingRecipe> {
    if stack.is_empty() {
        return None;
    }
    level
        .game_data()
        .and_then(|data| {
            data.recipes
                .find_processing(ProcessingKind::Pressing, stack)
        })
        .cloned()
}

/// The heat a blaze burner directly below the basin at `pos` provides
/// (`BasinBlockEntity.getHeatLevel`: the block below the basin, `create:blaze_burner`).
fn basin_heat(level: &Level, pos: BlockPos) -> HeatLevel {
    let below = BlockPos::new(pos.x, pos.y.saturating_sub(1), pos.z);
    crate::block::create_blaze::heat_level(level, below)
}

/// The first Create processing recipe of `kind` matching a basin's input stacks, with the slots
/// it consumes (`create:compacting` for the press, `create:mixing` for the mixer), and whether
/// the blaze burner `heat` satisfies the recipe's heat requirement.
fn basin_recipe(
    level: &Level,
    stacks: &[ItemStack],
    kind: ProcessingKind,
    heat: HeatLevel,
) -> Option<(ProcessingRecipe, Vec<usize>)> {
    level.game_data().and_then(|data| {
        data.recipes
            .find_processing_inputs_with_heat(kind, stacks, heat)
    })
}

/// The first `create:compacting`/`create:mixing` recipe matching the basin at `pos` (without
/// applying it): its contents and the blaze burner heat below it.
pub(crate) fn basin_recipe_entry(
    level: &Level,
    pos: BlockPos,
    kind: ProcessingKind,
) -> Option<ProcessingRecipe> {
    if !is_basin(level.block(pos).block()) {
        return None;
    }
    let BlockEntity::Dynamic(basin) = level.block_entity(pos)? else {
        return None;
    };
    let input = read_inventory(&basin.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let heat = basin_heat(level, pos);
    basin_recipe(level, &input, kind, heat).map(|(recipe, _)| recipe)
}

/// The current mixer recipe of the basin at `pos`: a `create:mixing` recipe (its
/// `processing_time`), else a shapeless crafting recipe matched by the basin input
/// (`find_basin_shapeless`; Create's mixer uses the default duration 100 for non
/// `StandardProcessingRecipe` recipes). Returns `(recipe id, processing time)`.
pub(crate) fn basin_mixing_entry(level: &Level, pos: BlockPos) -> Option<(String, i32)> {
    if !is_basin(level.block(pos).block()) {
        return None;
    }
    let BlockEntity::Dynamic(basin) = level.block_entity(pos)? else {
        return None;
    };
    let input = read_inventory(&basin.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let heat = basin_heat(level, pos);
    if let Some((recipe, _)) = basin_recipe(level, &input, ProcessingKind::Mixing, heat) {
        return Some((recipe.id, recipe.processing_time));
    }
    let (recipe, _) = level.game_data()?.recipes.find_basin_shapeless(&input)?;
    Some((recipe.id.clone(), 100))
}

/// `BasinRecipe.apply` of the basin at `pos` for the mixer: a `create:mixing` recipe, else a
/// shapeless crafting recipe (`find_basin_shapeless`: one item per ingredient consumed, the
/// result and the crafting remainders of the consumed items go into the output inventory).
/// Returns the input stacks before consumption for the client's particles, or `None` when no
/// recipe matches or the outputs do not fit.
pub(crate) fn apply_mixing_on_basin(level: &mut Level, pos: BlockPos) -> Option<Vec<ItemStack>> {
    if let Some(particles) = apply_on_basin(level, pos, ProcessingKind::Mixing) {
        return Some(particles);
    }
    if !is_basin(level.block(pos).block()) {
        return None;
    }
    let BlockEntity::Dynamic(basin) = level.block_entity(pos)? else {
        return None;
    };
    let input = read_inventory(&basin.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let output = read_inventory(&basin.data, OUTPUT_ITEMS_KEY, BASIN_SLOTS);
    let (result, used) = {
        let (recipe, used) = level.game_data()?.recipes.find_basin_shapeless(&input)?;
        let Crafting::Shapeless { result, .. } = &recipe.kind else {
            return None;
        };
        (result.clone(), used)
    };
    if result.is_empty() {
        return None;
    }
    let mut produced = vec![result];
    for &slot in &used {
        if let Some(remainder) = crafting_remainder(&input[slot]) {
            produced.push(remainder);
        }
    }
    let mut next_output = output;
    for stack in &produced {
        if insert_stacked_upto(&mut next_output, stack.clone()) < stack.count {
            return None;
        }
    }
    let particles: Vec<ItemStack> = input
        .iter()
        .filter(|stack| !stack.is_empty())
        .cloned()
        .collect();
    let mut next_input = input;
    for slot in used {
        next_input[slot].shrink(1);
        if next_input[slot].count <= 0 {
            next_input[slot] = ItemStack::EMPTY;
        }
    }
    if let Some(BlockEntity::Dynamic(basin)) = level.block_entity_mut(pos) {
        write_inventory(&mut basin.data, INPUT_ITEMS_KEY, &next_input);
        write_inventory(&mut basin.data, OUTPUT_ITEMS_KEY, &next_output);
    }
    level.send_block_entity_updated(pos);
    Some(particles)
}

/// `BasinRecipe.apply` of the basin at `pos` for the given processing `kind` (compacting for
/// the press, mixing for the mixer): one item per ingredient is consumed and the rolled results
/// go into the basin's output inventory. Returns the input stacks before consumption for the
/// client's particles, or `None` when no recipe matches or the outputs do not fit.
pub(crate) fn apply_on_basin(
    level: &mut Level,
    pos: BlockPos,
    kind: ProcessingKind,
) -> Option<Vec<ItemStack>> {
    if !is_basin(level.block(pos).block()) {
        return None;
    }
    let Some(BlockEntity::Dynamic(basin)) = level.block_entity(pos) else {
        return None;
    };
    let input = read_inventory(&basin.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let output = read_inventory(&basin.data, OUTPUT_ITEMS_KEY, BASIN_SLOTS);
    let heat = basin_heat(level, pos);
    let (recipe, used) = basin_recipe(level, &input, kind, heat)?;
    let rolled = recipe.roll_results(level.random());
    let mut next_output = output;
    for stack in &rolled {
        if insert_stacked_upto(&mut next_output, stack.clone()) < stack.count {
            // Basin output inventory has no room: Create rejects the recipe before consuming.
            return None;
        }
    }
    let particles: Vec<ItemStack> = input
        .iter()
        .filter(|stack| !stack.is_empty())
        .cloned()
        .collect();
    let mut next_input = input;
    for slot in used {
        next_input[slot].shrink(1);
        if next_input[slot].count <= 0 {
            next_input[slot] = ItemStack::EMPTY;
        }
    }
    if let Some(BlockEntity::Dynamic(basin)) = level.block_entity_mut(pos) {
        write_inventory(&mut basin.data, INPUT_ITEMS_KEY, &next_input);
        write_inventory(&mut basin.data, OUTPUT_ITEMS_KEY, &next_output);
    }
    level.send_block_entity_updated(pos);
    Some(particles)
}

/// `MechanicalPressBlockEntity.tryProcessOnBelt` with `BeltPressingCallbacks.whenItemHeld`:
/// presses the item held on the depot at `pos`. A single item is replaced by the first result
/// (`TransportedResult.convertTo(outputs)`); a larger stack loses one item and the results go
/// into the depot's `OutputBuffer` (`convertTo(outputs, held)`). Returns the particle items.
fn apply_on_depot(level: &mut Level, pos: BlockPos) -> Option<Vec<ItemStack>> {
    if !is_depot(level.block(pos).block()) {
        return None;
    }
    let Some(BlockEntity::Dynamic(depot)) = level.block_entity(pos) else {
        return None;
    };
    let mut held = read_held_item(&depot.data)?;
    let recipe = pressing_recipe(level, &held)?;
    let angle = held_angle(&depot.data);
    let mut buffer = read_inventory(&depot.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
    let particles = vec![held.clone()];
    let outputs = recipe.roll_results(level.random());
    let new_held = if held.count <= 1 {
        let mut outputs = outputs.into_iter();
        let first = outputs.next().filter(|stack| !stack.is_empty());
        for extra in outputs {
            insert_stacked(&mut buffer, extra);
        }
        first
    } else {
        held.shrink(1);
        for output in outputs {
            insert_stacked(&mut buffer, output);
        }
        Some(held)
    };
    if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
        write_held_item(&mut depot.data, new_held.as_ref(), 0.5, angle);
        write_inventory(&mut depot.data, OUTPUT_BUFFER_KEY, &buffer);
    }
    level.send_block_entity_updated(pos);
    Some(particles)
}

/// Whether `pos` is inside the `AABB(pos).deflate(0.125)` Create scans around a press.
fn in_deflated_aabb(pos: soulshale_base::Vec3, block: BlockPos) -> bool {
    const MARGIN: f64 = 0.125;
    let min_x = f64::from(block.x) + MARGIN;
    let max_x = f64::from(block.x) + 1.0 - MARGIN;
    let min_y = f64::from(block.y) + MARGIN;
    let max_y = f64::from(block.y) + 1.0 - MARGIN;
    let min_z = f64::from(block.z) + MARGIN;
    let max_z = f64::from(block.z) + 1.0 - MARGIN;
    (min_x..=max_x).contains(&pos.x)
        && (min_y..=max_y).contains(&pos.y)
        && (min_z..=max_z).contains(&pos.z)
}

/// `PressingBehaviour.applyInWorld` / `MechanicalPressBlockEntity.tryProcessInWorld`: presses
/// the item entities resting in the block below the press. A single item becomes the first
/// result in place; extra results (and every result of a stack larger than one, which loses
/// one item) are spawned as new item entities (`RecipeApplier.applyRecipeOn`).
fn apply_in_world(level: &mut Level, below: BlockPos) -> Vec<ItemStack> {
    let ids: Vec<EntityId> = level.entities.all_items().map(|(id, _)| id).collect();
    let mut particles = Vec::new();
    for id in ids {
        let Some(core) = level.entities.store.get(id) else {
            continue;
        };
        let pos = core.pos();
        if !in_deflated_aabb(pos, below) || !core.flags().contains(EntityFlags::ON_GROUND) {
            continue;
        }
        let Some(stack) = level.entities.item(id).map(|data| (*data.stack).clone()) else {
            continue;
        };
        if stack.is_empty() {
            continue;
        }
        let Some(recipe) = pressing_recipe(level, &stack) else {
            continue;
        };
        particles.push(stack.clone());
        let outputs = recipe.roll_results(level.random());
        if stack.count <= 1 {
            let mut outputs = outputs.into_iter();
            if let Some(first) = outputs.next() {
                if let Some(data) = level.entities.item_mut(id) {
                    *data.stack = first;
                }
            } else {
                level
                    .entities
                    .despawn_for(id, crate::gameplay_actions::remove_cause::DISCARD);
            }
            for extra in outputs {
                if !extra.is_empty() {
                    crate::block::drops::spawn_item_moving(level, pos, extra, None, 10, None);
                }
            }
        } else {
            if let Some(data) = level.entities.item_mut(id) {
                data.stack.shrink(1);
            }
            for output in outputs {
                if !output.is_empty() {
                    crate::block::drops::spawn_item_moving(level, pos, output, None, 10, None);
                }
            }
        }
    }
    particles
}

/// Whether an item entity resting in the block below the press matches a `create:pressing`
/// recipe (the scan `PressingBehaviour.tick` runs when the press is not running).
fn world_item_matches(level: &Level, below: BlockPos) -> bool {
    level.entities.all_items().any(|(id, data)| {
        let stack = &*data.stack;
        if stack.is_empty() {
            return false;
        }
        let Some(core) = level.entities.store.get(id) else {
            return false;
        };
        in_deflated_aabb(core.pos(), below)
            && core.flags().contains(EntityFlags::ON_GROUND)
            && pressing_recipe(level, stack).is_some()
    })
}

/// Whether the depot at `pos` holds an item with a `create:pressing` recipe.
fn depot_item_matches(level: &Level, pos: BlockPos) -> bool {
    if !is_depot(level.block(pos).block()) {
        return false;
    }
    let Some(BlockEntity::Dynamic(depot)) = level.block_entity(pos) else {
        return false;
    };
    read_held_item(&depot.data).is_some_and(|stack| pressing_recipe(level, &stack).is_some())
}

/// Whether the basin at `pos` holds items matching a `create:compacting` recipe.
fn basin_items_match(level: &Level, pos: BlockPos) -> bool {
    basin_recipe_entry(level, pos, ProcessingKind::Compacting).is_some()
}

/// One tick of the mechanical press's processing behaviour (`MechanicalPressBlockEntity.tick`
/// with `PressingBehaviour.tick`), called after the kinetic network update of the press.
pub fn tick_press(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_press(state.block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    let speed = kinetic::speed_of(&entity.data);
    let overstressed = matches!(
        entity.data.get(kinetic::OVERSTRESSED_KEY),
        Some(Tag::Byte(value)) if *value != 0
    );
    let effective_speed = if overstressed { 0.0 } else { speed };
    if effective_speed == 0.0 {
        return;
    }
    let running = bool_of(&entity.data, RUNNING_KEY);
    let mode = int_of(&entity.data, MODE_KEY);
    let mut finished = bool_of(&entity.data, FINISHED_KEY);
    let mut ticks = int_of(&entity.data, TICKS_KEY);
    let mut new_running = running;
    let mut new_mode = mode;
    let mut notify = false;
    let mut particles: Vec<ItemStack> = Vec::new();
    let below = BlockPos::new(pos.x, pos.y - 1, pos.z);
    let below2 = BlockPos::new(pos.x, pos.y - 2, pos.z);

    if running {
        let mut applied = false;
        if ticks == APPLY_TICKS {
            match mode {
                MODE_WORLD => {
                    particles = apply_in_world(level, below);
                    applied = !particles.is_empty();
                }
                MODE_BELT => {
                    if let Some(found) = apply_on_depot(level, below2) {
                        particles = found;
                        applied = true;
                    }
                }
                MODE_BASIN => {
                    if let Some(found) = apply_on_basin(level, below2, ProcessingKind::Compacting) {
                        particles = found;
                        applied = true;
                    }
                }
                _ => {}
            }
        }
        let prev = ticks;
        ticks += running_tick_speed(effective_speed);
        if prev < APPLY_TICKS && ticks >= APPLY_TICKS {
            ticks = APPLY_TICKS;
        }
        if ticks > FINISH_TICKS {
            // `PressingBehaviour.tick`: the cycle finished; clear and sync.
            new_running = false;
            finished = true;
            notify = true;
            particles.clear();
        } else if applied {
            notify = true;
        }
    } else {
        // The basin operator (`updateBasin`) starts the cycle when the basin matches a
        // compacting recipe, a depot starts it through `BeltProcessingCallbacks.onItemReceived`,
        // and otherwise Create scans the block below for item entities to press.
        let started = if depot_item_matches(level, below2) {
            Some(MODE_BELT)
        } else if basin_items_match(level, below2) {
            Some(MODE_BASIN)
        } else if world_item_matches(level, below) {
            Some(MODE_WORLD)
        } else {
            None
        };
        if let Some(started_mode) = started {
            new_mode = started_mode;
            new_running = true;
            ticks = 0;
            notify = true;
        }
    }

    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_press_state(&mut entity.data, new_running, new_mode, finished, ticks);
    }
    if notify {
        send_press_update(level, pos, &particles);
    }
}

/// Inserts `stack` into a depot from a press or crushing wheel (`DirectBeltInputBehaviour`):
/// an empty depot takes it as `HeldItem`, a depot that already holds an item takes it into its
/// `OutputBuffer` (merging into matching stacks) and returns the remainder that did not fit.
pub(crate) fn depot_insert(level: &mut Level, pos: BlockPos, stack: ItemStack) -> ItemStack {
    if stack.is_empty() || !is_depot(level.block(pos).block()) {
        return stack;
    }
    let Some(BlockEntity::Dynamic(depot)) = level.block_entity(pos) else {
        return stack;
    };
    if read_held_item(&depot.data).is_none() {
        if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
            write_held_item(&mut depot.data, Some(&stack), 0.5, 0);
        }
        level.send_block_entity_updated(pos);
        return ItemStack::EMPTY;
    }
    let mut buffer = read_inventory(&depot.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
    let moved = insert_stacked_upto(&mut buffer, stack.clone());
    if moved <= 0 {
        return stack;
    }
    if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
        write_inventory(&mut depot.data, OUTPUT_BUFFER_KEY, &buffer);
    }
    level.send_block_entity_updated(pos);
    let mut remainder = stack;
    remainder.shrink(moved);
    remainder
}

/// `SharedDepotBlockMethods.onUse`: using the top face of a depot picks up its held item and
/// output buffer into `taken`, then moves `hand` (when not empty) onto the depot and clears
/// `hand`. `None` when `pos` is not a depot with a block entity.
pub fn depot_use(level: &mut Level, pos: BlockPos, hand: &mut ItemStack) -> Option<Vec<ItemStack>> {
    if !is_depot(level.block(pos).block()) {
        return None;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return None;
    };
    let mut taken = Vec::new();
    if let Some(held) = read_held_item(&entity.data) {
        taken.push(held);
    }
    let buffer = read_inventory(&entity.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
    for stack in buffer {
        if !stack.is_empty() {
            taken.push(stack);
        }
    }
    let placed = if hand.is_empty() {
        None
    } else {
        Some(hand.clone())
    };
    *hand = ItemStack::EMPTY;
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_held_item(&mut entity.data, placed.as_ref(), 0.25, 0);
        write_inventory(
            &mut entity.data,
            OUTPUT_BUFFER_KEY,
            &vec![ItemStack::EMPTY; DEPOT_OUTPUT_SLOTS],
        );
    }
    level.send_block_entity_updated(pos);
    Some(taken)
}

/// `BasinBlock.useItemOn` with an empty hand: removes every item of the basin's input and
/// output inventories (`itemCapability`) and returns them.
pub fn basin_take_all(level: &mut Level, pos: BlockPos) -> Vec<ItemStack> {
    if !is_basin(level.block(pos).block()) {
        return Vec::new();
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return Vec::new();
    };
    let input = read_inventory(&entity.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let output = read_inventory(&entity.data, OUTPUT_ITEMS_KEY, BASIN_SLOTS);
    let taken: Vec<ItemStack> = input
        .into_iter()
        .chain(output)
        .filter(|stack| !stack.is_empty())
        .collect();
    if taken.is_empty() {
        return taken;
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_inventory(
            &mut entity.data,
            INPUT_ITEMS_KEY,
            &vec![ItemStack::EMPTY; BASIN_SLOTS],
        );
        write_inventory(
            &mut entity.data,
            OUTPUT_ITEMS_KEY,
            &vec![ItemStack::EMPTY; BASIN_SLOTS],
        );
    }
    level.send_block_entity_updated(pos);
    taken
}

/// Inserts `stack` into a basin's input inventory (`InputItems`, 9 slots) and returns the
/// remainder that did not fit.
fn basin_insert(level: &mut Level, pos: BlockPos, stack: &ItemStack) -> ItemStack {
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return stack.clone();
    };
    let mut input = read_inventory(&entity.data, INPUT_ITEMS_KEY, BASIN_SLOTS);
    let moved = insert_stacked_upto(&mut input, stack.clone());
    if moved <= 0 {
        return stack.clone();
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_inventory(&mut entity.data, INPUT_ITEMS_KEY, &input);
    }
    level.send_block_entity_updated(pos);
    let mut remainder = stack.clone();
    remainder.shrink(moved);
    remainder
}

/// `DepotBlock.updateEntityAfterFallOn` (`SharedDepotBlockMethods.onLanded`) and
/// `BasinBlock.updateEntityAfterFallOn`: item entities falling onto an empty depot settle on
/// it; those falling into a basin join its input inventory (the remainder stays on the entity).
pub fn on_item_fall(level: &mut Level, item: EntityId, landing: BlockPos) -> bool {
    let Some(entity_stack) = level.entities.item(item).map(|data| (*data.stack).clone()) else {
        return false;
    };
    if entity_stack.is_empty() {
        return false;
    }
    let mut depot_pos = None;
    let mut basin_pos = None;
    for pos in [BlockPos::new(landing.x, landing.y + 1, landing.z), landing] {
        if !level.is_loaded(pos) {
            continue;
        }
        let block = level.block(pos).block();
        if depot_pos.is_none() && is_depot(block) {
            depot_pos = Some(pos);
        }
        if basin_pos.is_none() && is_basin(block) {
            basin_pos = Some(pos);
        }
    }
    if let Some(pos) = depot_pos {
        let empty = match level.block_entity(pos) {
            Some(BlockEntity::Dynamic(depot)) => read_held_item(&depot.data).is_none(),
            _ => false,
        };
        if !empty {
            return false;
        }
        if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
            write_held_item(&mut depot.data, Some(&entity_stack), 0.5, 0);
        }
        level.send_block_entity_updated(pos);
        level
            .entities
            .despawn_for(item, crate::gameplay_actions::remove_cause::DISCARD);
        return true;
    }
    if let Some(pos) = basin_pos {
        let remainder = basin_insert(level, pos, &entity_stack);
        if remainder.count >= entity_stack.count {
            return false;
        }
        if remainder.is_empty() {
            level
                .entities
                .despawn_for(item, crate::gameplay_actions::remove_cause::DISCARD);
        } else if let Some(data) = level.entities.item_mut(item) {
            *data.stack = remainder;
        }
        return true;
    }
    false
}
