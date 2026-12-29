//! Create's `create:item_application` recipes on placed blocks: `ManualApplicationRecipe` when a
//! player uses an item on a block (`PlayerInteractEvent.RightClickBlock`) and a deployer's USE
//! mode world interaction (`DeployerHandler.activate`, target two blocks in front).
//!
//! A recipe matches when the block at the target has an item (its `BlockItem`; for dynamic
//! blocks the same-name item whose `ItemInfo::block` is the block) accepted by the first
//! ingredient and the held stack by the second. The first result is rolled: when it is a block
//! item the block becomes that block's default state with matching properties copied from the
//! old state (`BlockHelper.copyProperties`), otherwise it becomes air. The old block is removed
//! without drops (`Level.destroyBlock(pos, false)`) and the remaining rolled results are popped
//! at the position (`Block.popResource`, skipped when the first result is a block item:
//! `ItemApplicationRecipe.getRollableResultsExceptBlock`). Unless the recipe has
//! `keep_held_item` or the user is creative, one held item is consumed, with its crafting
//! remainder replacing an emptied stack or popped at the position.
//!
//! Not simulated: the copper break sound and Create's casing advancements, and tool durability
//! damage for damageable held items (item application recipes in Create use stackable items).

use soulshale_base::BlockPos;
use soulshale_base::random::RandomSource;
use soulshale_data::block::BlockState;
use soulshale_data::item::ItemId;
use soulshale_gamedata::recipe::ProcessingResult;
use soulshale_item::item::ItemStack;

use crate::block::create_machine::crafting_remainder;
use crate::state::level::Level;

/// Whether a `create:item_application` recipe applies the held stack to the block at `pos`.
pub(crate) fn has_recipe(level: &Level, pos: BlockPos, held: &ItemStack) -> bool {
    if held.is_empty() || !level.is_loaded(pos) {
        return false;
    }
    let state = level.block(pos);
    level
        .game_data()
        .and_then(|data| data.recipes.find_item_application(state, held))
        .is_some()
}

/// `ProcessingRecipe.rollResults` for one output (chance 1 always succeeds).
fn roll_result(result: &ProcessingResult, random: &mut impl RandomSource) -> Option<ItemStack> {
    let roll = random.next_float();
    if result.chance < 1.0 && roll > result.chance {
        return None;
    }
    (result.count > 0 && result.item != 0).then(|| ItemStack::new(result.item, result.count))
}

/// `BlockHelper.copyProperties`: the properties of `old` that the new block also has with a
/// compatible value are copied onto `new`.
fn copy_properties(old: BlockState, mut new: BlockState) -> BlockState {
    for (name, value) in old.properties() {
        if let Some(updated) = new.with_by_name(name, value) {
            new = updated;
        }
    }
    new
}

/// Applies a `create:item_application` recipe at the block `pos` (manual right-click or a
/// deployer's USE mode on a world block). `held` loses one item unless the recipe keeps it or
/// `creative` is true. Returns whether a recipe was applied.
pub(crate) fn apply_on_block(
    level: &mut Level,
    pos: BlockPos,
    held: &mut ItemStack,
    creative: bool,
) -> bool {
    if held.is_empty() || !level.is_loaded(pos) {
        return false;
    }
    let state = level.block(pos);
    if state.is_air() {
        return false;
    }
    let Some(recipe) = level
        .game_data()
        .and_then(|data| data.recipes.find_item_application(state, held))
        .cloned()
    else {
        return false;
    };
    let first_result = recipe.results.first();
    let first_block_item = first_result.is_some_and(|result| ItemId(result.item).block().is_some());
    let new_state = match first_result {
        Some(result) => roll_result(result, level.random())
            .and_then(|stack| ItemId(stack.item).block())
            .map_or(BlockState::AIR, |block| {
                copy_properties(state, block.default_state())
            }),
        None => BlockState::AIR,
    };
    // `ItemApplicationRecipe.getRollableResultsExceptBlock`: the first block result becomes the
    // placed block, the other results pop as items (all of them when the first is not a block).
    let extra = if first_block_item {
        &recipe.results[1..]
    } else {
        &recipe.results[..]
    };
    let mut popped = Vec::new();
    for result in extra {
        if let Some(stack) = roll_result(result, level.random()) {
            popped.push(stack);
        }
    }
    // `ManualApplicationRecipe.manualApplicationRecipesApplyInWorld`: destroy without drops,
    // place the transformed state (flags 3 = update neighbours and clients), pop the results.
    level.destroy_block(pos, false, None);
    level.set_block(pos, new_state, crate::update::ALL);
    for stack in popped {
        crate::block::drops::pop_resource(level, pos, stack);
    }
    if !creative && !recipe.keep_held {
        let remainder = crafting_remainder(held);
        held.shrink(1);
        if held.is_empty() {
            if let Some(remainder) = remainder {
                *held = remainder;
            }
        } else if let Some(remainder) = remainder {
            crate::block::drops::pop_resource(level, pos, remainder);
        }
    }
    true
}
