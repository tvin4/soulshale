//! Create's deployer in Soulshale's own Rust world: `create:deployer`
//! (`create:deployer` block entity).
//!
//! The deployer is a directional kinetic block (`facing`, rotation axis from the default
//! `axis_along_first=true` mapping of `DirectionalAxisKineticBlock`, shafts along that axis,
//! stress impact 4). Its block entity stores Create's `DeployerBlockEntity` NBT: `State`
//! (`WAITING` 0, `EXPANDING` 1, `RETRACTING` 2, `DUMPING` 3), `Mode` (`PUNCH` 0, `USE` 1),
//! `Timer`, `Powered`, `HeldItem` (the ItemStack in the fake player's main hand, mirrored as
//! the `Inventory` list for the client's hand render), `Overflow`, `Fistbump` and `Reach`.
//!
//! Driven, the deployer runs Create's arm cycle with `timer` 1000 and `getTimerSpeed() =
//! (int) clamp(|speed * 2|, 8, 512)` ticks per tick: waiting -> expanding (1000 ticks down)
//! -> activate and retracting (1000 ticks down) -> waiting (500 ticks). Activating on its
//! target two blocks in front: a depot receives a `create:deploying` recipe (or, as Create's
//! `ManualApplicationRecipe.asDeploying`, a `create:item_application` recipe) applied to its
//! held item, and a world block in USE mode receives a `create:item_application` recipe
//! (`create_application.rs`: e.g. andesite alloy on a stripped log becomes an andesite casing).
//! Deploying looks up Create's `create:deploying` recipe for the depot's held item (first
//! ingredient) and the deployer's held stack (second ingredient): one item of the target stack
//! is converted into the rolled results (a single item is replaced in place, a larger stack
//! loses one item and results go into the depot's `OutputBuffer`), and the held stack is
//! consumed unless the recipe's `keep_held_item` is true (tools such as axes keep their item;
//! otherwise one item is used with its crafting remainder in place of an emptied stack). Using
//! the deployer's front face swaps the clicked stack with its held item
//! (`DeployerBlock.useItemOn`).
//!
//! Not simulated yet: other world block interaction (`PUNCH` breaking/harvesting, block `USE`
//! actions beyond `create:item_application`), redstone locking, filter slots, overflow item
//! collection and tool durability damage.

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::ProcessingRecipe;
use soulshale_item::item::ItemStack;
use soulshale_item::item_nbt::{stack_from_nbt, stack_to_nbt};
use soulshale_nbt::{Compound, List, Tag};

use crate::block::create_machine::{
    crafting_remainder, insert_stacked, read_inventory, write_inventory,
};
use crate::block::create_press::{
    DEPOT_OUTPUT_SLOTS, OUTPUT_BUFFER_KEY, held_angle, is_depot, read_held_item, write_held_item,
};
use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::{BlockEntity, DynamicBlockEntity};

/// Create's deployer block entity type.
pub const DEPLOYER: &str = "create:deployer";

/// The deployer's saved `DeployerBlockEntity` fields.
pub const STATE_KEY: &str = "State";
pub const MODE_KEY: &str = "Mode";
pub const TIMER_KEY: &str = "Timer";
pub const POWERED_KEY: &str = "Powered";
pub const INVENTORY_KEY: &str = "Inventory";
pub const HELD_ITEM_KEY: &str = "HeldItem";
pub const OVERFLOW_KEY: &str = "Overflow";
pub const FISTBUMP_KEY: &str = "Fistbump";
pub const REACH_KEY: &str = "Reach";

/// `DeployerBlockEntity.State` ordinals.
const STATE_WAITING: i32 = 0;
const STATE_EXPANDING: i32 = 1;
const STATE_RETRACTING: i32 = 2;
/// `DeployerBlockEntity.Mode` ordinals.
const MODE_USE: i32 = 1;
/// Arm cycle timers (`DeployerBlockEntity.start` / `tick`).
const EXPAND_TIMER: i32 = 1000;
const RETRACT_TIMER: i32 = 1000;
const WAIT_TIMER: i32 = 500;

/// Whether `block` is Create's deployer.
#[inline]
pub fn is_deployer(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == DEPLOYER)
}

/// Initializes a freshly created deployer block entity with Create's default fields (`Speed`
/// is seeded by [`kinetic::seed`]).
pub fn seed(entity: &mut DynamicBlockEntity) {
    if soulshale_data::dynamic::block_entity_name(entity.kind) != Some(DEPLOYER) {
        return;
    }
    for (key, value) in [
        (STATE_KEY, Tag::Int(STATE_WAITING)),
        (MODE_KEY, Tag::Int(MODE_USE)),
        (TIMER_KEY, Tag::Int(0)),
        (POWERED_KEY, Tag::Byte(0)),
        (OVERFLOW_KEY, Tag::List(List(Vec::new()))),
        (FISTBUMP_KEY, Tag::Byte(0)),
        (REACH_KEY, Tag::Float(0.0)),
    ] {
        if entity.data.get(key).is_none() {
            entity.data.insert(key, value);
        }
    }
    if entity.data.get(HELD_ITEM_KEY).is_none() {
        write_deployer_held(&mut entity.data, &ItemStack::EMPTY);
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

fn bool_of(data: &Compound, key: &str) -> bool {
    match data.get(key) {
        Some(Tag::Byte(v)) => *v != 0,
        Some(Tag::Int(v)) => *v != 0,
        _ => false,
    }
}

/// Writes the deployer's held stack as `HeldItem` (`ItemStack.saveOptional` compound) and as
/// the fake player's `Inventory` list (slot 0), which the unmodified client renders in hand.
fn write_deployer_held(data: &mut Compound, stack: &ItemStack) {
    let mut held = Compound::new();
    let mut entries = Vec::new();
    if !stack.is_empty() {
        let source = stack_to_nbt(stack);
        let mut slot = Compound::new();
        slot.insert("Slot", Tag::Byte(0));
        for (name, value) in source.iter() {
            held.insert(name, value.clone());
            slot.insert(name, value.clone());
        }
        entries.push(Tag::Compound(slot));
    }
    data.insert(HELD_ITEM_KEY, Tag::Compound(held));
    data.insert(INVENTORY_KEY, Tag::List(List(entries)));
}

/// Reads the deployer's held stack (`HeldItem`, falling back to `Inventory` slot 0).
fn read_deployer_held(data: &Compound) -> ItemStack {
    if let Some(Tag::Compound(held)) = data.get(HELD_ITEM_KEY) {
        let stack = stack_from_nbt(held);
        if !stack.is_empty() {
            return stack;
        }
    }
    if let Some(Tag::List(list)) = data.get(INVENTORY_KEY) {
        for entry in &list.0 {
            if let Tag::Compound(compound) = entry {
                let stack = stack_from_nbt(compound);
                if !stack.is_empty() {
                    return stack;
                }
            }
        }
    }
    ItemStack::EMPTY
}

/// `DeployerBlockEntity.getTimerSpeed`: `(int) clamp(|speed * 2|, 8, 512)`, 0 at a standstill.
fn timer_speed(speed: f32) -> i32 {
    if speed == 0.0 {
        return 0;
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java's float to int cast truncates"
    )]
    let ticks = (speed * 2.0).abs().clamp(8.0, 512.0) as i32;
    ticks
}

/// The facing offset of a deployer state (`facing` property).
fn facing_of(state: BlockState) -> Option<(String, (i32, i32, i32))> {
    let facing = state.value_by_name("facing")?;
    let offset = match facing {
        "down" => (0, -1, 0),
        "up" => (0, 1, 0),
        "north" => (0, 0, -1),
        "south" => (0, 0, 1),
        "west" => (-1, 0, 0),
        "east" => (1, 0, 0),
        _ => return None,
    };
    Some((facing.to_owned(), offset))
}

/// The first recipe matching the held stack deployed onto `target`: a `create:deploying`
/// recipe, else a `create:item_application` recipe (Create converts item application recipes to
/// deployer recipes: `ManualApplicationRecipe.asDeploying`).
fn deploying_recipe(
    level: &Level,
    target: &ItemStack,
    held: &ItemStack,
) -> Option<ProcessingRecipe> {
    let recipes = &level.game_data()?.recipes;
    recipes
        .find_deploying(target, held)
        .or_else(|| recipes.find_item_application_item(target, held))
        .cloned()
}

/// Whether the deployer's target position holds a depot item with a deploying recipe for
/// `held` (the check `BeltDeployerCallbacks.onItemReceived` makes before `start()`).
fn depot_has_recipe(level: &Level, depot: BlockPos, held: &ItemStack) -> bool {
    if held.is_empty() || !is_depot(level.block(depot).block()) {
        return false;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(depot) else {
        return false;
    };
    read_held_item(&entity.data)
        .is_some_and(|target| deploying_recipe(level, &target, held).is_some())
}

/// `BeltDeployerCallbacks.activate` on the depot at `pos`: applies the deploying recipe to one
/// item of the depot's held stack (replacing a single item or shrinking a larger stack, with
/// extra results in the depot's `OutputBuffer`) and consumes `held` unless the recipe keeps
/// it. Returns whether a recipe was applied.
fn activate_on_depot(level: &mut Level, pos: BlockPos, held: &mut ItemStack) -> bool {
    if !is_depot(level.block(pos).block()) {
        return false;
    }
    let Some(BlockEntity::Dynamic(depot)) = level.block_entity(pos) else {
        return false;
    };
    let Some(mut target) = read_held_item(&depot.data) else {
        return false;
    };
    let Some(recipe) = deploying_recipe(level, &target, held) else {
        return false;
    };
    let angle = held_angle(&depot.data);
    let mut buffer = read_inventory(&depot.data, OUTPUT_BUFFER_KEY, DEPOT_OUTPUT_SLOTS);
    let outputs = recipe.roll_results(level.random());
    let new_held = if target.count <= 1 {
        let mut outputs = outputs.into_iter();
        let first = outputs.next().filter(|stack| !stack.is_empty());
        for extra in outputs {
            insert_stacked(&mut buffer, extra);
        }
        first
    } else {
        target.shrink(1);
        for output in outputs {
            insert_stacked(&mut buffer, output);
        }
        Some(target)
    };
    if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
        write_held_item(&mut depot.data, new_held.as_ref(), 0.5, angle);
        write_inventory(&mut depot.data, OUTPUT_BUFFER_KEY, &buffer);
    }
    level.send_block_entity_updated(pos);
    // `BeltDeployerCallbacks.activate`: keep the held item when the recipe says so, otherwise
    // use one item (with its crafting remainder replacing an emptied stack).
    if !recipe.keep_held {
        let remainder = crafting_remainder(held);
        held.shrink(1);
        if held.is_empty() {
            if let Some(remainder) = remainder {
                *held = remainder;
            }
        } else if let Some(remainder) = remainder {
            insert_stacked(&mut buffer, remainder);
            if let Some(BlockEntity::Dynamic(depot)) = level.block_entity_mut(pos) {
                write_inventory(&mut depot.data, OUTPUT_BUFFER_KEY, &buffer);
            }
            level.send_block_entity_updated(pos);
        }
    }
    true
}

/// Swaps the stack in `hand` with the deployer's held item (`DeployerBlock.useItemOn` on the
/// deployer's front face). `hand` becomes the old held item; `None` when `pos` is not a
/// deployer with a block entity.
pub fn deployer_swap(level: &mut Level, pos: BlockPos, hand: &mut ItemStack) -> Option<()> {
    if !is_deployer(level.block(pos).block()) {
        return None;
    }
    let BlockEntity::Dynamic(entity) = level.block_entity(pos)? else {
        return None;
    };
    let mut current = read_deployer_held(&entity.data);
    // `current` becomes the player's clicked stack; `hand` becomes the old deployer item.
    std::mem::swap(&mut current, hand);
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_deployer_held(&mut entity.data, &current);
    }
    level.send_block_entity_updated(pos);
    Some(())
}

/// One tick of the deployer (`DeployerBlockEntity.tick` + `BeltDeployerCallbacks`), called
/// after the kinetic network update of the deployer.
pub fn tick_deployer(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_deployer(state.block()) {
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
    let mut state_code = int_of(&entity.data, STATE_KEY, STATE_WAITING);
    let mode = int_of(&entity.data, MODE_KEY, MODE_USE);
    let mut timer = int_of(&entity.data, TIMER_KEY, 0);
    let powered = bool_of(&entity.data, POWERED_KEY);
    let mut held = read_deployer_held(&entity.data);
    let timer_step = timer_speed(effective_speed);
    let mut held_changed = false;

    if timer > 0 {
        // Count the arm timer down; Create returns for this tick regardless.
        timer -= timer_step;
        if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
            entity.data.insert(TIMER_KEY, Tag::Int(timer));
        }
        return;
    }

    match state_code {
        STATE_WAITING => {
            if powered {
                return;
            }
            let Some((_, offset)) = facing_of(state) else {
                return;
            };
            let target = BlockPos::new(
                pos.x + offset.0 * 2,
                pos.y + offset.1 * 2,
                pos.z + offset.2 * 2,
            );
            // `DeployerBlockEntity.tick` WAITING: USE mode starts only when
            // `DeployerHandler.shouldActivate` would act on the target. Supported here: a depot
            // with a deploying/item application recipe, or a placed block with an
            // item application recipe.
            let can_use = mode == MODE_USE
                && (depot_has_recipe(level, target, &held)
                    || crate::block::create_application::has_recipe(level, target, &held));
            if can_use {
                // `start()`: extend the arm.
                state_code = STATE_EXPANDING;
                timer = EXPAND_TIMER;
            } else {
                return;
            }
        }
        STATE_EXPANDING => {
            // Facing down onto a depot: `BeltDeployerCallbacks.activate` on the depot two
            // blocks below; otherwise USE mode applies `create:item_application` to the block
            // two blocks in front (`DeployerHandler.activate`).
            let mut applied = false;
            if let Some((facing, offset)) = facing_of(state) {
                let target = BlockPos::new(
                    pos.x + offset.0 * 2,
                    pos.y + offset.1 * 2,
                    pos.z + offset.2 * 2,
                );
                if facing == "down" {
                    let depot = BlockPos::new(pos.x, pos.y - 2, pos.z);
                    if activate_on_depot(level, depot, &mut held) {
                        held_changed = true;
                        applied = true;
                    }
                }
                if !applied && mode == MODE_USE {
                    if crate::block::create_application::apply_on_block(
                        level, target, &mut held, false,
                    ) {
                        held_changed = true;
                    }
                }
            }
            state_code = STATE_RETRACTING;
            timer = RETRACT_TIMER;
        }
        STATE_RETRACTING => {
            state_code = STATE_WAITING;
            timer = WAIT_TIMER;
        }
        _ => {
            // DUMPING or an unknown state returns to waiting.
            state_code = STATE_WAITING;
            timer = WAIT_TIMER;
        }
    }

    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.data.insert(STATE_KEY, Tag::Int(state_code));
        entity.data.insert(TIMER_KEY, Tag::Int(timer));
        if state_code == STATE_EXPANDING {
            entity.data.insert(REACH_KEY, Tag::Float(0.75));
        }
        if held_changed {
            write_deployer_held(&mut entity.data, &held);
        }
    }
    level.send_block_entity_updated(pos);
}

/// Whether `face` is the deployer's front face (`DeployerBlock.useItemOn` only swaps the held
/// item when its front face is clicked).
pub(crate) fn is_front_face(state: BlockState, face: soulshale_base::Direction) -> bool {
    let Some(facing) = state.value_by_name("facing") else {
        return false;
    };
    matches!(
        (face, facing),
        (soulshale_base::Direction::Up, "up")
            | (soulshale_base::Direction::Down, "down")
            | (soulshale_base::Direction::North, "north")
            | (soulshale_base::Direction::South, "south")
            | (soulshale_base::Direction::West, "west")
            | (soulshale_base::Direction::East, "east")
    )
}
