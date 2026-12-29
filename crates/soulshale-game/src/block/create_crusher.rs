//! Create's crushing wheels in Soulshale's own Rust world: `create:crushing_wheel`
//! (`create:crushing_wheel` block entity) and the invisible gap block between a wheel pair,
//! `create:crushing_wheel_controller` (`create:crushing_wheel_controller`).
//!
//! Two crushing wheels of the same `axis` separated by one empty block along a perpendicular
//! direction form a crusher (`CrushingWheelBlock.updateControllers`): the gap block becomes a
//! `create:crushing_wheel_controller` with `facing` computed from the axis cross product and
//! the wheel's rotation direction, and `valid=true` while both wheels spin in opposite
//! directions (meshing at the gap). A stopped wheel, a missing partner or wheels spinning the
//! same way remove the controller (or clear `valid`), as in Create.
//!
//! The controller stores Create's `CrushingWheelControllerBlockEntity` NBT: `Speed` (the
//! crushingspeed, `|adjacent wheel speed| / 50`) and `Inventory` (a 32-slot
//! `ProcessingInventory`: `Items`, `Size`, `ProcessingTime`, `RecipeTime`, `AppliedRecipe`).
//! Driven, it takes an item entity resting in its gap (`create:crushing` recipes, falling back
//! to `create:milling` like Create's controller) into slot 0, counts `ProcessingTime` down by
//! `clamp(crushingspeed * 4 / factor, 0.25, 20)` per tick (`factor` is `log2(count)` for a
//! fresh stack, 1 after applying), rolls the recipe into slots 1.. when it drops below 20
//! ticks, and when the timer runs out inserts the results into a depot below (or below and one
//! block along a horizontal `facing`) or pops them out below the controller as item entities.

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::{ProcessingKind, ProcessingRecipe};
use soulshale_item::item::ItemStack;
use soulshale_item::item_nbt::stack_to_nbt;
use soulshale_nbt::{Compound, List, Tag};
use soulshale_world::entity::EntityId;

use crate::block::create_machine::{crafting_remainder, max_stack_of, read_inventory};
use crate::block::create_press::{depot_insert, is_depot};
use crate::block::kinetic;
use crate::level::update;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's block entity type names of the crushing wheels and their controller.
pub const WHEEL: &str = "create:crushing_wheel";
pub const CONTROLLER: &str = "create:crushing_wheel_controller";

/// The controller's saved fields (`CrushingWheelControllerBlockEntity.write`).
pub const SPEED_KEY: &str = "Speed";
pub const INVENTORY_KEY: &str = "Inventory";

/// `ProcessingInventory` fields inside `Inventory` (NeoForge `ItemStackHandler` + Create).
const ITEMS_KEY: &str = "Items";
const SIZE_KEY: &str = "Size";
const PROCESSING_TIME_KEY: &str = "ProcessingTime";
const RECIPE_TIME_KEY: &str = "RecipeTime";
const APPLIED_RECIPE_KEY: &str = "AppliedRecipe";

/// `new ProcessingInventory(...)` (`super(32)`).
const SLOTS: usize = 32;

/// Processing timer thresholds of the crushing controller.
const APPLY_BELOW_TICKS: f32 = 20.0;
const MIN_STEP: f32 = 0.25;
const MAX_STEP: f32 = 20.0;

/// The six directions with their axis index, `AxisDirection.getStep` and block offset.
const DIRS: [(usize, i32, (i32, i32, i32)); 6] = [
    (0, -1, (-1, 0, 0)),
    (0, 1, (1, 0, 0)),
    (1, -1, (0, -1, 0)),
    (1, 1, (0, 1, 0)),
    (2, -1, (0, 0, -1)),
    (2, 1, (0, 0, 1)),
];

/// Whether `block` is Create's crushing wheel.
#[inline]
pub fn is_wheel(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == WHEEL)
}

/// Whether `block` is Create's crushing wheel controller.
#[inline]
pub fn is_controller(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == CONTROLLER)
}

/// Whether block entity type `kind` is the crushing wheel controller ticker.
#[inline]
pub fn is_controller_kind(kind: u16) -> bool {
    soulshale_data::dynamic::block_entity_name(kind) == Some(CONTROLLER)
}

/// Initializes a freshly created crushing wheel controller block entity with Create's default
/// fields (`Speed` 0 and an empty processing inventory). The wheel's `Speed` is seeded by
/// [`kinetic::seed`].
pub fn seed(entity: &mut DynamicBlockEntity) {
    if !is_controller_kind(entity.kind) {
        return;
    }
    if entity.data.get(SPEED_KEY).is_none() {
        entity.data.insert(SPEED_KEY, Tag::Float(0.0));
    }
    if entity.data.get(INVENTORY_KEY).is_none() {
        let inventory = ProcessingInventory {
            items: vec![ItemStack::EMPTY; SLOTS],
            remaining: 0.0,
            recipe_time: 0.0,
            applied: false,
        };
        write_processing_inventory(&mut entity.data, &inventory);
    }
}

fn wheel_axis(state: BlockState) -> Option<usize> {
    match state.value_by_name("axis")? {
        "x" => Some(0),
        "y" => Some(1),
        "z" => Some(2),
        _ => None,
    }
}

fn axis_vec(axis: usize) -> (f64, f64, f64) {
    match axis {
        0 => (1.0, 0.0, 0.0),
        1 => (0.0, 1.0, 0.0),
        _ => (0.0, 0.0, 1.0),
    }
}

fn float_of(data: &Compound, key: &str) -> f32 {
    match data.get(key) {
        Some(Tag::Float(v)) => *v,
        Some(Tag::Double(v)) => *v as f32,
        Some(Tag::Int(v)) => *v as f32,
        _ => 0.0,
    }
}

fn bool_of(data: &Compound, key: &str) -> bool {
    match data.get(key) {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        _ => false,
    }
}

/// The controller's `ProcessingInventory` (`ItemStackHandler` plus processing NBT); shared with
/// the mechanical saw's identically shaped `ProcessingInventory` NBT.
pub(crate) struct ProcessingInventory {
    pub(crate) items: Vec<ItemStack>,
    pub(crate) remaining: f32,
    pub(crate) recipe_time: f32,
    pub(crate) applied: bool,
}

pub(crate) fn read_processing_inventory(data: &Compound) -> ProcessingInventory {
    let items = read_inventory(data, INVENTORY_KEY, SLOTS);
    let mut remaining = 0.0;
    let mut recipe_time = 0.0;
    let mut applied = false;
    if let Some(Tag::Compound(handler)) = data.get(INVENTORY_KEY) {
        remaining = float_of(handler, PROCESSING_TIME_KEY);
        recipe_time = float_of(handler, RECIPE_TIME_KEY);
        applied = bool_of(handler, APPLIED_RECIPE_KEY);
    }
    ProcessingInventory {
        items,
        remaining,
        recipe_time,
        applied,
    }
}

pub(crate) fn write_processing_inventory(data: &mut Compound, inventory: &ProcessingInventory) {
    let mut entries = Vec::new();
    for (slot, stack) in inventory.items.iter().enumerate() {
        if stack.is_empty() {
            continue;
        }
        let source = stack_to_nbt(stack);
        let mut entry = Compound::new();
        entry.insert("Slot", Tag::Int(i32::try_from(slot).unwrap_or(i32::MAX)));
        for (name, value) in source.iter() {
            entry.insert(name, value.clone());
        }
        entries.push(Tag::Compound(entry));
    }
    let mut handler = Compound::new();
    handler.insert(ITEMS_KEY, Tag::List(List(entries)));
    handler.insert(
        SIZE_KEY,
        Tag::Int(i32::try_from(inventory.items.len()).unwrap_or(i32::MAX)),
    );
    handler.insert(PROCESSING_TIME_KEY, Tag::Float(inventory.remaining));
    handler.insert(RECIPE_TIME_KEY, Tag::Float(inventory.recipe_time));
    handler.insert(APPLIED_RECIPE_KEY, Tag::Byte(i8::from(inventory.applied)));
    data.insert(INVENTORY_KEY, Tag::Compound(handler));
}

/// The first `create:crushing` recipe matching `stack`, falling back to `create:milling` as
/// `CrushingWheelControllerBlockEntity.findRecipe` does.
fn crushing_recipe(level: &Level, stack: &ItemStack) -> Option<ProcessingRecipe> {
    if stack.is_empty() {
        return None;
    }
    let data = level.game_data()?;
    data.recipes
        .find_processing(ProcessingKind::Crushing, stack)
        .or_else(|| data.recipes.find_processing(ProcessingKind::Milling, stack))
        .cloned()
}

/// `ItemHelper.addToList`: merges `stack` into a matching result stack of `list` up to its max
/// stack size, else appends it.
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

/// `CrushingWheelControllerBlockEntity.applyRecipe`: rolls the recipe for every item of the
/// input stack into slots 1.. (slot 0 stays empty), adding the input's crafting remainder, or
/// clears the inventory when no recipe matches.
fn apply_recipe(level: &mut Level, inventory: &mut ProcessingInventory) {
    let input = inventory.items[0].clone();
    let recipe = crushing_recipe(level, &input);
    for slot in inventory.items.iter_mut() {
        *slot = ItemStack::EMPTY;
    }
    let Some(recipe) = recipe else {
        return;
    };
    let mut results: Vec<ItemStack> = Vec::new();
    for _ in 0..input.count.max(0) {
        for stack in recipe.roll_results(level.random()) {
            add_to_list(&mut results, stack);
        }
    }
    if let Some(remainder) = crafting_remainder(&input) {
        add_to_list(&mut results, remainder);
    }
    for (index, stack) in results.into_iter().enumerate() {
        let slot = index + 1;
        if slot >= SLOTS {
            break;
        }
        inventory.items[slot] = stack;
    }
}

/// `CrushingWheelControllerBlock.updateSpeed` of `CrushingWheelBlock.updateControllers`: writes
/// the controller's `crushingspeed` (`|wheel speed| / 50`, 0 while invalid) into its block
/// entity and syncs it when it changed.
fn write_controller_speed(level: &mut Level, pos: BlockPos, speed: f32) {
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    if !is_controller_kind(entity.kind) {
        return;
    }
    if float_of(&entity.data, SPEED_KEY) == speed {
        return;
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.data.insert(SPEED_KEY, Tag::Float(speed));
    }
    level.send_block_entity_updated(pos);
}

/// The facing Create gives a controller for a wheel pair (`CrushingWheelBlock.updateControllers`):
/// `Direction.getNearest(axisVec × dirAxisVec × sign(speed) × dirStep)`, the tangential
/// direction of the wheel at the gap.
fn controller_facing(axis: usize, dir_axis: usize, dir_step: i32, self_speed: f32) -> &'static str {
    let a = axis_vec(axis);
    let b = axis_vec(dir_axis);
    let cross = (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    );
    let sign = if self_speed > 0.0 { 1.0 } else { -1.0 } * f64::from(dir_step);
    let v = (cross.0 * sign, cross.1 * sign, cross.2 * sign);
    let (ax, ay, az) = (v.0.abs(), v.1.abs(), v.2.abs());
    if ax >= ay && ax >= az {
        if v.0 > 0.0 { "east" } else { "west" }
    } else if ay >= az {
        if v.1 > 0.0 { "up" } else { "down" }
    } else if v.2 > 0.0 {
        "south"
    } else {
        "north"
    }
}

/// Drops a controller's processing inventory as item entities (`ItemHelper.dropContents` in
/// `CrushingWheelControllerBlock.onRemove`).
fn drop_controller_contents(level: &mut Level, pos: BlockPos) {
    let inventory = match level.block_entity(pos) {
        Some(BlockEntity::Dynamic(entity)) if is_controller_kind(entity.kind) => {
            read_processing_inventory(&entity.data)
        }
        _ => return,
    };
    let at = soulshale_base::Vec3::new(
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 0.5,
        f64::from(pos.z) + 0.5,
    );
    for stack in inventory.items {
        if !stack.is_empty() {
            crate::block::drops::spawn_item_moving(level, at, stack, None, 10, None);
        }
    }
}

/// `CrushingWheelBlockEntity.fixControllers` / `CrushingWheelBlock.updateControllers`: for each
/// direction perpendicular to the wheel's axis, places or updates the crushing wheel controller
/// one block away when another wheel of the same axis sits one block beyond it (valid while
/// both wheels spin in opposite directions), and removes the controller when no matching
/// partner wheel is present.
pub fn update_controllers(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_wheel(state.block()) {
        return;
    }
    let Some(axis) = wheel_axis(state) else {
        return;
    };
    let self_speed = match level.block_entity(pos) {
        Some(BlockEntity::Dynamic(entity))
            if soulshale_data::dynamic::block_entity_name(entity.kind) == Some(WHEEL) =>
        {
            kinetic::speed_of(&entity.data)
        }
        _ => 0.0,
    };
    for (dir_axis, dir_step, offset) in DIRS {
        if dir_axis == axis {
            continue;
        }
        let neighbor = BlockPos::new(pos.x + offset.0, pos.y + offset.1, pos.z + offset.2);
        let other = BlockPos::new(
            pos.x + offset.0 * 2,
            pos.y + offset.1 * 2,
            pos.z + offset.2 * 2,
        );
        if !level.is_loaded(neighbor) || !level.is_loaded(other) {
            continue;
        }
        let neighbor_state = level.block(neighbor);
        let neighbor_is_controller = is_controller(neighbor_state.block());
        let other_state = level.block(other);
        let mut active = false;
        let mut valid = false;
        let mut facing = "down";
        if is_wheel(other_state.block()) && wheel_axis(other_state) == Some(axis) {
            active = true;
            let other_speed = match level.block_entity(other) {
                Some(BlockEntity::Dynamic(wheel))
                    if soulshale_data::dynamic::block_entity_name(wheel.kind) == Some(WHEEL) =>
                {
                    kinetic::speed_of(&wheel.data)
                }
                _ => 0.0,
            };
            if self_speed != 0.0 && other_speed != 0.0 && (self_speed > 0.0) != (other_speed > 0.0)
            {
                valid = true;
                facing = controller_facing(axis, dir_axis, dir_step, self_speed);
            }
        }
        if !active {
            if neighbor_is_controller {
                drop_controller_contents(level, neighbor);
                level.set_block(
                    neighbor,
                    crate::compat::block_ids::AIR.default_state(),
                    update::ALL,
                );
            }
            continue;
        }
        let valid_text = if valid { "true" } else { "false" };
        if neighbor_is_controller {
            // The controller block entity's `Speed` is the crushingspeed (`updateSpeed`), 0
            // while the wheels do not crush (stopped, same rotation direction).
            let crush_speed = if valid { self_speed.abs() / 50.0 } else { 0.0 };
            write_controller_speed(level, neighbor, crush_speed);
        }
        let Some(controller) = BlockId::by_name(CONTROLLER) else {
            continue;
        };
        let mut desired = controller.default_state();
        let Some(with_facing) = desired.with_by_name("facing", facing) else {
            continue;
        };
        desired = with_facing;
        // `valid` is not one of the Vanilla state properties the dynamic registry models (the
        // internal state space keeps only `facing`); the block entity's `Speed` carries the
        // validity. When the property is modelled it is updated too.
        if let Some(with_valid) = desired.with_by_name("valid", valid_text) {
            desired = with_valid;
        }
        if neighbor_is_controller {
            if neighbor_state == desired {
                continue;
            }
        } else if !neighbor_state.is_air() {
            continue;
        }
        level.set_block(neighbor, desired, update::ALL);
    }
}

/// Whether an item entity at `p` rests in (or falls through) the gap block `pos`.
fn in_reach_box(p: soulshale_base::Vec3, pos: BlockPos) -> bool {
    let cx = f64::from(pos.x) + 0.5;
    let cz = f64::from(pos.z) + 0.5;
    (p.x - cx).abs() <= 0.5
        && (p.z - cz).abs() <= 0.5
        && p.y >= f64::from(pos.y) + 0.05
        && p.y <= f64::from(pos.y) + 1.75
}

/// The first item entity in the gap with a crushing (or milling) recipe.
fn find_item_to_intake(level: &Level, pos: BlockPos) -> Option<(EntityId, ItemStack, i32)> {
    let ids: Vec<EntityId> = level.entities.all_items().map(|(id, _)| id).collect();
    for id in ids {
        let Some(core) = level.entities.store.get(id) else {
            continue;
        };
        if !in_reach_box(core.pos(), pos) {
            continue;
        }
        let Some(stack) = level.entities.item(id).map(|data| (*data.stack).clone()) else {
            continue;
        };
        if stack.is_empty() {
            continue;
        }
        let Some(recipe) = crushing_recipe(level, &stack) else {
            continue;
        };
        return Some((id, stack, recipe.processing_time));
    }
    None
}

/// Where processed items leave the controller: a depot below (or below and one block along a
/// horizontal `facing`); `None` when facing up (Create ejects item entities instead).
fn output_target(pos: BlockPos, state: BlockState) -> Option<BlockPos> {
    match state.value_by_name("facing").unwrap_or("down") {
        "up" => None,
        "north" => Some(BlockPos::new(pos.x, pos.y - 1, pos.z - 1)),
        "south" => Some(BlockPos::new(pos.x, pos.y - 1, pos.z + 1)),
        "west" => Some(BlockPos::new(pos.x - 1, pos.y - 1, pos.z)),
        "east" => Some(BlockPos::new(pos.x + 1, pos.y - 1, pos.z)),
        _ => Some(BlockPos::new(pos.x, pos.y - 1, pos.z)),
    }
}

fn write_controller(level: &mut Level, pos: BlockPos, inventory: &ProcessingInventory, speed: f32) {
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.data.insert(SPEED_KEY, Tag::Float(speed));
        write_processing_inventory(&mut entity.data, inventory);
    }
}

/// One tick of the crushing wheel controller (`CrushingWheelControllerBlockEntity.tick` on the
/// server side): updates the crushingspeed from the adjacent wheels, runs the processing timer
/// and recipe application of a stored item, or takes an item entity resting in the gap.
pub fn tick_controller(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_controller(state.block()) {
        return;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return;
    };
    if !is_controller_kind(entity.kind) {
        return;
    }
    let mut inventory = read_processing_inventory(&entity.data);
    let speed = float_of(&entity.data, SPEED_KEY);
    if speed <= 0.0 {
        return;
    }
    let occupied = inventory.items.iter().any(|stack| !stack.is_empty());
    if occupied {
        let factor = if inventory.applied {
            1.0
        } else {
            let count = inventory.items[0].count;
            if count <= 0 {
                0.0
            } else {
                (f64::from(count)).ln() as f32 / 2.0_f64.ln() as f32
            }
        };
        let raw = if factor == 0.0 {
            f32::INFINITY
        } else {
            (speed * 4.0) / factor
        };
        let step = raw.clamp(MIN_STEP, MAX_STEP);
        inventory.remaining -= step;
        if inventory.remaining < APPLY_BELOW_TICKS && !inventory.applied {
            apply_recipe(level, &mut inventory);
            inventory.applied = true;
            write_controller(level, pos, &inventory, speed);
            level.send_block_entity_updated(pos);
            return;
        }
        if inventory.remaining > 0.0 {
            write_controller(level, pos, &inventory, speed);
            return;
        }
        // The timer ran out: hand the results to a depot or eject them below.
        inventory.remaining = 0.0;
        let stacks: Vec<ItemStack> = inventory
            .items
            .iter()
            .filter(|stack| !stack.is_empty())
            .cloned()
            .collect();
        for slot in inventory.items.iter_mut() {
            *slot = ItemStack::EMPTY;
        }
        inventory.applied = false;
        inventory.recipe_time = 0.0;
        let target = output_target(pos, state);
        for stack in stacks {
            let mut leftover = stack;
            if let Some(target) = target
                && is_depot(level.block(target).block())
            {
                leftover = depot_insert(level, target, leftover);
            }
            if !leftover.is_empty() {
                let at = soulshale_base::Vec3::new(
                    f64::from(pos.x) + 0.5,
                    f64::from(pos.y) - 0.5,
                    f64::from(pos.z) + 0.5,
                );
                crate::block::drops::spawn_item_moving(level, at, leftover, None, 10, None);
            }
        }
        write_controller(level, pos, &inventory, speed);
        level.send_block_entity_updated(pos);
        return;
    }
    // Empty controller: take an item entity from the gap into slot 0.
    if let Some((item, stack, recipe_time)) = find_item_to_intake(level, pos) {
        inventory.items[0] = stack;
        inventory.remaining = recipe_time as f32;
        inventory.recipe_time = recipe_time as f32;
        inventory.applied = false;
        level
            .entities
            .despawn_for(item, crate::gameplay_actions::remove_cause::DISCARD);
        write_controller(level, pos, &inventory, speed);
        level.send_block_entity_updated(pos);
        return;
    }
}
