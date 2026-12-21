//! `simple_block` with the special placement it delegates to: `DoublePlantBlock.placeAt`.

use serde_json::Value;
use soulshale_base::BlockPos;
use soulshale_data::block::property::{DOUBLE_BLOCK_HALF, WATERLOGGED};
use soulshale_data::block::values::DoubleBlockHalf;
use soulshale_data::block::{BlockId, BlockState, ids};

use super::util::is_water;
use crate::Error;
use crate::feature::region::WorldGenRegion;
use crate::feature::{
    BlockStateProvider, FeatureContext, FeatureParser, FeatureType, bool_or, field,
};
use soulshale_block::{can_be_replaced, can_survive};

/// `simple_block`: one block from a provider if it can survive; double plants get both halves.
#[derive(Debug)]
pub struct SimpleBlockFeature {
    to_place: BlockStateProvider,
    schedule_tick: bool,
}

impl FeatureType for SimpleBlockFeature {
    fn parse(json: &Value, parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Ok(Self {
            to_place: parser.state_provider(field(json, "to_place")?)?,
            schedule_tick: bool_or(json, "schedule_tick", false),
        })
    }

    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let Some(state) = self
            .to_place
            .get_optional_state(ctx.level, ctx.random, origin)
        else {
            return false;
        };
        if !can_survive(ctx.level, state, origin) {
            return false;
        }
        // The level and the feature share one random. Neighbour updates (e.g. a
        // displaced berry bush dropping berries) draw before the next placement.
        let swap_random = |ctx: &mut FeatureContext<'_, '_>| {
            if let Some(level) = ctx.level.live_level().and_then(|l| l.shared_random())
                && let Some(random) = ctx.random.legacy_mut()
            {
                std::mem::swap(level, random);
            }
        };
        let block = state.block();
        if is_double_plant(block) {
            let above = ctx.level.block(origin.offset(0, 1, 0));
            if !above.is_air()
                && (state.fluid_state() != above.fluid_state() || !can_be_replaced(above))
            {
                return false;
            }
        }
        swap_random(ctx);
        if is_double_plant(block) {
            place_double_plant(ctx.level, state, origin, 2);
        } else {
            ctx.level.set_block(origin, state, 2);
        }
        swap_random(ctx);
        if self.schedule_tick {
            let placed = ctx.level.block(origin).block();
            ctx.level.schedule_block_tick(origin, placed);
        }
        true
    }
}

/// `block instanceof DoublePlantBlock`: tall flowers and grasses, tall seagrass, small
/// dripleaf and the pitcher plant and crop.
fn is_double_plant(block: BlockId) -> bool {
    matches!(
        block,
        ids::TALL_SEAGRASS
            | ids::SUNFLOWER
            | ids::LILAC
            | ids::ROSE_BUSH
            | ids::PEONY
            | ids::TALL_GRASS
            | ids::LARGE_FERN
            | ids::PITCHER_CROP
            | ids::PITCHER_PLANT
            | ids::SMALL_DRIPLEAF
    )
}

/// `DoublePlantBlock.copyWaterloggedFrom(level, pos, state)`.
fn copy_waterlogged_from(
    level: &WorldGenRegion<'_>,
    pos: BlockPos,
    state: BlockState,
) -> BlockState {
    if state.get(WATERLOGGED).is_some() {
        state.set(WATERLOGGED, is_water(level.fluid(pos)))
    } else {
        state
    }
}

/// `DoublePlantBlock.placeAt(level, state, lowerPos, updateType)`.
pub(crate) fn place_double_plant(
    level: &mut WorldGenRegion<'_>,
    state: BlockState,
    lower: BlockPos,
    update_flags: i32,
) {
    let upper = lower.offset(0, 1, 0);
    let lower_state = copy_waterlogged_from(
        level,
        lower,
        state.set(DOUBLE_BLOCK_HALF, DoubleBlockHalf::Lower),
    );
    level.set_block(lower, lower_state, update_flags);
    let upper_state = copy_waterlogged_from(
        level,
        upper,
        state.set(DOUBLE_BLOCK_HALF, DoubleBlockHalf::Upper),
    );
    level.set_block(upper, upper_state, update_flags);
}
