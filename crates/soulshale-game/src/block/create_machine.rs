//! Create's processing block entities in Soulshale's own Rust world: the millstone
//! (`create:millstone`, block entity type `create:millstone`).
//!
//! The block entity stores Create's fields so unmodified Create clients render and read it:
//! `InputInventory` and `OutputInventory` (`ItemStackHandler` NBT: `Size` and `Items`), `Timer`
//! and the kinetic fields (`Speed`, `Source`, ...) of the kinetic network. With rotation from
//! its bottom shaft it looks up a `create:milling` recipe for the input stack, counts the
//! processing time down (Create's `clamp(|speed| / 16, 1, 512)` ticks per tick) and rolls the
//! results into the 9-slot output, which an empty-hand use moves to the player's inventory.
//! Items dropped onto the millstone enter its input slot when a milling recipe accepts them.

use soulshale_base::BlockPos;
use soulshale_data::block::{BlockId, BlockState};
use soulshale_gamedata::recipe::{ProcessingKind, ProcessingRecipe};
use soulshale_item::item::ItemStack;
use soulshale_item::item_nbt::{stack_from_nbt, stack_to_nbt};
use soulshale_nbt::{Compound, List, Tag};
use soulshale_world::entity::EntityId;

use crate::block::kinetic;
use crate::state::level::Level;
use crate::state::level::block_entity::BlockEntity;

/// Create's millstone block entity type (`create:millstone`).
pub const MILLSTONE: &str = "create:millstone";
/// Create's inventory fields of the millstone block entity.
pub const INPUT_KEY: &str = "InputInventory";
pub const OUTPUT_KEY: &str = "OutputInventory";
/// Create's processing timer field (ticks remaining at speed 16).
pub const TIMER_KEY: &str = "Timer";
/// Slots of the millstone's output inventory (`new ItemStackHandler(9)`).
const OUTPUT_SLOTS: usize = 9;
/// `ItemStackHandler.getSlotLimit` default, used by Create's "is any output full" check.
const SLOT_LIMIT: i32 = 64;

/// Whether `block` is Create's millstone.
#[inline]
pub fn is_millstone(block: BlockId) -> bool {
    soulshale_data::dynamic::block_info(block.0).is_some_and(|info| info.name == MILLSTONE)
}

/// Reads one `ItemStackHandler` compound (`Size`, `Items` with `Slot` and the item's fields).
pub(crate) fn read_inventory(data: &Compound, key: &str, size: usize) -> Vec<ItemStack> {
    let mut items = vec![ItemStack::EMPTY; size];
    let Some(Tag::Compound(handler)) = data.get(key) else {
        return items;
    };
    let Some(Tag::List(List(entries))) = handler.get("Items") else {
        return items;
    };
    for entry in entries {
        let Tag::Compound(compound) = entry else {
            continue;
        };
        let Some(slot) = compound
            .get("Slot")
            .and_then(Tag::as_i64)
            .and_then(|value| usize::try_from(value).ok())
            .filter(|&slot| slot < size)
        else {
            continue;
        };
        let stack = stack_from_nbt(compound);
        if !stack.is_empty() {
            items[slot] = stack;
        }
    }
    items
}

/// Writes one `ItemStackHandler` compound in NeoForge 21.1's format.
pub(crate) fn write_inventory(data: &mut Compound, key: &str, items: &[ItemStack]) {
    let mut entries = Vec::new();
    for (slot, stack) in items.iter().enumerate() {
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
    handler.insert("Items", Tag::List(List(entries)));
    handler.insert(
        "Size",
        Tag::Int(i32::try_from(items.len()).unwrap_or(i32::MAX)),
    );
    data.insert(key, Tag::Compound(handler));
}

fn timer_of(data: &Compound) -> i32 {
    match data.get(TIMER_KEY) {
        Some(Tag::Int(value)) => *value,
        Some(Tag::Long(value)) => i32::try_from(*value).unwrap_or(i32::MAX),
        _ => 0,
    }
}

/// `ItemStack.getMaxStackSize` of a stack.
pub(crate) fn max_stack_of(stack: &ItemStack) -> i32 {
    let limit = i32::from(
        soulshale_data::item::ItemId(stack.item)
            .info()
            .max_stack_size,
    );
    if limit <= 0 { SLOT_LIMIT } else { limit }
}

/// `ItemHandlerHelper.insertItemStacked`: merges into matching slots, then fills empty slots;
/// like Create's `MillstoneBlockEntity` the remainder of a full output is ignored. Returns how
/// many items were moved.
pub(crate) fn insert_stacked_upto(slots: &mut [ItemStack], mut stack: ItemStack) -> i32 {
    if stack.is_empty() {
        return 0;
    }
    let original = stack.count;
    let limit = max_stack_of(&stack);
    for slot in slots.iter_mut() {
        if slot.is_empty() || !slot.same_item_same_components(&stack) {
            continue;
        }
        let space = limit - slot.count;
        if space <= 0 {
            continue;
        }
        let moved = stack.count.min(space);
        slot.count += moved;
        stack.shrink(moved);
        if stack.is_empty() {
            return original;
        }
    }
    for slot in slots.iter_mut() {
        if !slot.is_empty() {
            continue;
        }
        let moved = stack.count.min(limit);
        let mut placed = stack.clone();
        placed.count = moved;
        *slot = placed;
        stack.shrink(moved);
        if stack.is_empty() {
            return original;
        }
    }
    original - stack.count
}

/// [`insert_stacked_upto`] discarding the remainder.
pub(crate) fn insert_stacked(slots: &mut [ItemStack], stack: ItemStack) {
    let _ = insert_stacked_upto(slots, stack);
}

/// `ItemStack.getCraftingRemainingItem` of the 1.21.1 items the server knows: the item's
/// `use_remainder` (food `using_converts_to`, e.g. bowl for mushroom stew).
pub(crate) fn crafting_remainder(stack: &ItemStack) -> Option<ItemStack> {
    let info = soulshale_data::item::ItemId(stack.item).info();
    if info.use_remainder.is_empty() {
        return None;
    }
    soulshale_data::registry::ITEM
        .id(info.use_remainder)
        .filter(|&id| id != 0)
        .map(|id| ItemStack::new(id, 1))
}

/// The first `create:milling` recipe matching `stack` in the level's game data (cloned so the
/// level can be mutated afterwards).
fn milling_recipe(level: &Level, stack: &ItemStack) -> Option<ProcessingRecipe> {
    if stack.is_empty() {
        return None;
    }
    level
        .game_data()
        .and_then(|data| data.recipes.find_processing(ProcessingKind::Milling, stack))
        .cloned()
}

/// One tick of the millstone's kinetic network and processing (`MillstoneBlockEntity.tick`).
pub fn tick(level: &mut Level, pos: BlockPos, state: BlockState) {
    if !is_millstone(state.block()) {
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
    let mut input = read_inventory(&entity.data, INPUT_KEY, 1);
    let mut output = read_inventory(&entity.data, OUTPUT_KEY, OUTPUT_SLOTS);
    let mut timer = timer_of(&entity.data);
    // Create returns while any output slot is full (count == slot limit).
    if output.iter().any(|stack| stack.count >= SLOT_LIMIT) {
        return;
    }
    #[allow(clippy::cast_possible_truncation, reason = "Java's float to int cast")]
    let processing_speed = ((effective_speed / 16.0).abs() as i32).clamp(1, 512);
    let mut changed = false;
    if timer > 0 {
        timer -= processing_speed;
        changed = true;
        if timer <= 0 {
            if let Some(recipe) = milling_recipe(level, &input[0]) {
                let remainder = crafting_remainder(&input[0]);
                input[0].shrink(1);
                let rolled = recipe.roll_results(level.random());
                for stack in rolled {
                    insert_stacked(&mut output, stack);
                }
                if let Some(remainder) = remainder {
                    insert_stacked(&mut output, remainder);
                }
            }
        }
    } else if !input[0].is_empty() {
        timer = milling_recipe(level, &input[0]).map_or(100, |recipe| recipe.processing_time);
        changed = true;
    }
    if !changed {
        return;
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        entity.data.insert(TIMER_KEY, Tag::Int(timer));
        write_inventory(&mut entity.data, INPUT_KEY, &input);
        write_inventory(&mut entity.data, OUTPUT_KEY, &output);
    }
    level.send_block_entity_updated(pos);
}

/// Moves every non-empty stack of the millstone's output inventory out of it (Create's
/// empty-hand `useItemOn`).
pub fn take_output(level: &mut Level, pos: BlockPos) -> Vec<ItemStack> {
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return Vec::new();
    };
    if !is_millstone(level.block(pos).block()) {
        return Vec::new();
    }
    let output = read_inventory(&entity.data, OUTPUT_KEY, OUTPUT_SLOTS);
    let taken: Vec<ItemStack> = output
        .into_iter()
        .filter(|stack| !stack.is_empty())
        .collect();
    if taken.is_empty() {
        return taken;
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_inventory(
            &mut entity.data,
            OUTPUT_KEY,
            &vec![ItemStack::EMPTY; OUTPUT_SLOTS],
        );
    }
    level.send_block_entity_updated(pos);
    taken
}

/// Whether the millstone at `pos` accepts `stack` into its input (`MillstoneInventoryHandler`:
/// a valid milling ingredient and a free or matching input slot).
fn accepts_input(level: &Level, pos: BlockPos, stack: &ItemStack) -> bool {
    if stack.is_empty() || milling_recipe(level, stack).is_none() {
        return false;
    }
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return false;
    };
    let input = read_inventory(&entity.data, INPUT_KEY, 1);
    input[0].is_empty()
        || (input[0].same_item_same_components(stack) && input[0].count < max_stack_of(&input[0]))
}

/// Inserts up to a stack of `stack` into the millstone's input slot; returns the stack moved
/// (empty when nothing fit).
fn insert_input(level: &mut Level, pos: BlockPos, stack: &ItemStack) -> ItemStack {
    let Some(BlockEntity::Dynamic(entity)) = level.block_entity(pos) else {
        return ItemStack::EMPTY;
    };
    let mut input = read_inventory(&entity.data, INPUT_KEY, 1);
    if !input[0].is_empty() && !input[0].same_item_same_components(stack) {
        return ItemStack::EMPTY;
    }
    let limit = max_stack_of(stack);
    let space = limit - input[0].count;
    let moved = stack.count.min(space);
    if moved <= 0 {
        return ItemStack::EMPTY;
    }
    if input[0].is_empty() {
        let mut placed = stack.clone();
        placed.count = moved;
        input[0] = placed;
    } else {
        input[0].count += moved;
    }
    if let Some(BlockEntity::Dynamic(entity)) = level.block_entity_mut(pos) {
        write_inventory(&mut entity.data, INPUT_KEY, &input);
    }
    level.send_block_entity_updated(pos);
    let mut moved_stack = stack.clone();
    moved_stack.count = moved;
    moved_stack
}

/// `MillstoneBlock.updateEntityAfterFallOn`: an item entity landing on a millstone gives its
/// stack to the input slot when a milling recipe accepts it (`true` when the millstone took
/// it; the entity is shrunk or discarded).
pub fn on_item_fall(level: &mut Level, item: EntityId, landing: BlockPos) -> bool {
    let Some(entity_stack) = level.entities.item(item).map(|data| (*data.stack).clone()) else {
        return false;
    };
    if entity_stack.is_empty() {
        return false;
    }
    // `Iterate.hereAndBelow(entity.blockPosition())`: the millstone is the landed block or the
    // block above it (the item entity's own block position).
    let mut target = None;
    for pos in [BlockPos::new(landing.x, landing.y + 1, landing.z), landing] {
        if is_millstone(level.block(pos).block()) && accepts_input(level, pos, &entity_stack) {
            target = Some(pos);
            break;
        }
    }
    let Some(pos) = target else {
        // Create's depot, basin and saw take falling items too.
        return crate::block::create_press::on_item_fall(level, item, landing)
            || crate::block::create_saw::on_item_fall(level, item, landing);
    };
    let moved = insert_input(level, pos, &entity_stack);
    if moved.is_empty() {
        return false;
    }
    let remaining = entity_stack.count - moved.count;
    if remaining <= 0 {
        level
            .entities
            .despawn_for(item, crate::gameplay_actions::remove_cause::DISCARD);
    } else if let Some(data) = level.entities.item_mut(item) {
        data.stack.shrink(moved.count);
    }
    true
}
