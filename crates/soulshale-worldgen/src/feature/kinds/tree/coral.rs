//! Coral trees, claws and mushrooms (`CoralTreeFeature`, `CoralClawFeature`, `CoralMushroomFeature`).
//!
//! 1.21.1 has the three classic no-configuration features that pick a random coral block from
//! `#minecraft:coral_blocks` and place it with `CoralFeature.placeCoralBlock` (fans, sea pickles,
//! wall fans). 26.x instead takes a placed feature (`feature`) to place at every coral position;
//! both forms are parsed here.

use serde_json::Value;
use soulshale_base::jcast;
use soulshale_base::random::RandomSource;
use soulshale_base::{BlockPos, Direction};
use soulshale_data::block::property::FACING;
use soulshale_data::block::{BlockId, BlockState, ids};

use super::{HORIZONTAL, clockwise, counter_clockwise, random_horizontal, shuffle};
use super::super::terrain::is;
use crate::Error;
use crate::blocks::BlockSet;
use crate::feature::region::{WorldGenRegion, flags};
use crate::feature::{FeatureContext, FeatureParser, FeatureType, PlacedFeatureId};

/// The tags `CoralFeature` picks its blocks from, in tag order (1.21.1).
#[derive(Debug)]
struct CoralBlocks {
    coral_blocks: Vec<BlockId>,
    corals: Vec<BlockId>,
    wall_corals: Vec<BlockId>,
    /// `#minecraft:corals` (`state.is(BlockTags.CORALS)`).
    coral_tag: BlockSet,
}

impl CoralBlocks {
    fn new(parser: &FeatureParser<'_>) -> Self {
        Self {
            coral_blocks: parser.tag_blocks("minecraft:coral_blocks"),
            corals: parser.tag_blocks("minecraft:corals"),
            wall_corals: parser.tag_blocks("minecraft:wall_corals"),
            coral_tag: parser
                .block_set(&Value::String("#minecraft:corals".to_owned()))
                .unwrap_or_default(),
        }
    }

    fn random_of<R: RandomSource>(blocks: &[BlockId], random: &mut R) -> Option<BlockId> {
        if blocks.is_empty() {
            None
        } else {
            Some(blocks[jcast::index(random.next_int_bounded(jcast::len(blocks.len())))])
        }
    }

    /// `CoralFeature.placeCoralBlock(level, random, pos, state)`.
    fn place_coral_block<R: RandomSource>(
        &self,
        level: &mut WorldGenRegion<'_>,
        random: &mut R,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        let above = pos.relative(Direction::Up);
        let current = level.block(pos);
        if !(is(current, ids::WATER) || self.coral_tag.contains(current))
            || !is(level.block(above), ids::WATER)
        {
            return false;
        }
        level.set_block(pos, state, flags::ALL);
        if random.next_float() < 0.25 {
            if let Some(block) = Self::random_of(&self.corals, random) {
                level.set_block(above, block.default_state(), flags::CLIENTS);
            }
        } else if random.next_float() < 0.05 {
            let pickle = ids::SEA_PICKLE.default_state();
            let state = pickle
                .with_by_name("pickles", &(random.next_int_bounded(4) + 1).to_string())
                .unwrap_or(pickle);
            level.set_block(above, state, flags::CLIENTS);
        }
        for direction in HORIZONTAL {
            if random.next_float() < 0.2 {
                let side = pos.relative(direction);
                if is(level.block(side), ids::WATER) {
                    if let Some(block) = Self::random_of(&self.wall_corals, random) {
                        let fan = block.default_state();
                        let fan = fan.with(FACING, direction).unwrap_or(fan);
                        level.set_block(side, fan, flags::CLIENTS);
                    }
                }
            }
        }
        true
    }
}

/// `minecraft:coral_tree` (`CoralTreeFeature`).
#[derive(Debug)]
pub struct CoralTreeFeature {
    feature: Option<PlacedFeatureId>,
    blocks: Option<CoralBlocks>,
}

impl CoralTreeFeature {
    fn parse_config(json: &Value, parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        if let Some(feature) = json.get("feature") {
            Ok(Self {
                feature: Some(parser.placed(feature)?),
                blocks: None,
            })
        } else {
            Ok(Self {
                feature: None,
                blocks: Some(CoralBlocks::new(parser)),
            })
        }
    }

    fn place_at(
        &self,
        ctx: &mut FeatureContext<'_, '_>,
        pos: BlockPos,
        coral: Option<BlockState>,
    ) -> bool {
        match self.feature {
            Some(feature) => ctx.place_placed(feature, pos),
            None => self.blocks.as_ref().unwrap().place_coral_block(
                ctx.level,
                ctx.random,
                pos,
                coral.unwrap_or(BlockState::AIR),
            ),
        }
    }
}

impl FeatureType for CoralTreeFeature {
    fn parse(json: &Value, parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Self::parse_config(json, parser)
    }

    /// `CoralTreeFeature.place`.
    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let coral = if self.feature.is_some() {
            None
        } else {
            let blocks = self.blocks.as_ref().unwrap();
            let Some(block) = CoralBlocks::random_of(&blocks.coral_blocks, ctx.random) else {
                return false;
            };
            Some(block.default_state())
        };
        let mut pos = origin;
        let trunk_height = ctx.random.next_int_bounded(3) + 1;
        for _ in 0..trunk_height {
            if !self.place_at(ctx, pos, coral) {
                return true;
            }
            pos = pos.offset(0, 1, 0);
        }
        let trunk_top = pos;
        let branches = ctx.random.next_int_bounded(3) + 2;
        let mut directions = HORIZONTAL;
        shuffle(&mut directions, ctx.random);
        for &branch_direction in &directions[..jcast::index(branches)] {
            let mut pos = trunk_top.relative(branch_direction);
            let branch_height = ctx.random.next_int_bounded(5) + 2;
            let mut segment_length = 0;
            let mut j = 0;
            while j < branch_height && self.place_at(ctx, pos, coral) {
                segment_length += 1;
                pos = pos.offset(0, 1, 0);
                if j == 0 || segment_length >= 2 && ctx.random.next_float() < 0.25 {
                    pos = pos.relative(branch_direction);
                    segment_length = 0;
                }
                j += 1;
            }
        }
        true
    }
}

/// `minecraft:coral_claw` (`CoralClawFeature`).
#[derive(Debug)]
pub struct CoralClawFeature {
    feature: Option<PlacedFeatureId>,
    blocks: Option<CoralBlocks>,
}

impl CoralClawFeature {
    fn place_at(
        &self,
        ctx: &mut FeatureContext<'_, '_>,
        pos: BlockPos,
        coral: Option<BlockState>,
    ) -> bool {
        match self.feature {
            Some(feature) => ctx.place_placed(feature, pos),
            None => self.blocks.as_ref().unwrap().place_coral_block(
                ctx.level,
                ctx.random,
                pos,
                coral.unwrap_or(BlockState::AIR),
            ),
        }
    }
}

impl FeatureType for CoralClawFeature {
    fn parse(json: &Value, parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        if let Some(feature) = json.get("feature") {
            Ok(Self {
                feature: Some(parser.placed(feature)?),
                blocks: None,
            })
        } else {
            Ok(Self {
                feature: None,
                blocks: Some(CoralBlocks::new(parser)),
            })
        }
    }

    /// `CoralClawFeature.place`.
    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let coral = if self.feature.is_some() {
            None
        } else {
            let blocks = self.blocks.as_ref().unwrap();
            let Some(block) = CoralBlocks::random_of(&blocks.coral_blocks, ctx.random) else {
                return false;
            };
            Some(block.default_state())
        };
        if !self.place_at(ctx, origin, coral) {
            return false;
        }
        let claw_direction = random_horizontal(ctx.random);
        let branches = ctx.random.next_int_bounded(2) + 2;
        let mut possible = [
            claw_direction,
            clockwise(claw_direction),
            counter_clockwise(claw_direction),
        ];
        shuffle(&mut possible, ctx.random);
        for &branch_direction in &possible[..jcast::index(branches)] {
            let mut pos = origin;
            let sideways_length = ctx.random.next_int_bounded(2) + 1;
            pos = pos.relative(branch_direction);
            let (segment_direction, inward_length) = if branch_direction == claw_direction {
                (claw_direction, ctx.random.next_int_bounded(3) + 2)
            } else {
                pos = pos.offset(0, 1, 0);
                let choices = [branch_direction, Direction::Up];
                let segment = choices[jcast::index(ctx.random.next_int_bounded(2))];
                (segment, ctx.random.next_int_bounded(3) + 3)
            };
            let mut i = 0;
            while i < sideways_length && self.place_at(ctx, pos, coral) {
                pos = pos.relative(segment_direction);
                i += 1;
            }
            pos = pos.relative(segment_direction.opposite());
            pos = pos.offset(0, 1, 0);
            for _ in 0..inward_length {
                pos = pos.relative(claw_direction);
                if !self.place_at(ctx, pos, coral) {
                    break;
                }
                if ctx.random.next_float() < 0.25 {
                    pos = pos.offset(0, 1, 0);
                }
            }
        }
        true
    }
}

/// `minecraft:coral_mushroom` (`CoralMushroomFeature`, 1.21.1).
#[derive(Debug)]
pub struct CoralMushroomFeature {
    blocks: CoralBlocks,
}

impl FeatureType for CoralMushroomFeature {
    fn parse(_json: &Value, parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Ok(Self {
            blocks: CoralBlocks::new(parser),
        })
    }

    /// `CoralMushroomFeature.placeFeature`.
    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let Some(block) = CoralBlocks::random_of(&self.blocks.coral_blocks, ctx.random) else {
            return false;
        };
        let coral = block.default_state();
        let x_size = ctx.random.next_int_bounded(3) + 3;
        let y_size = ctx.random.next_int_bounded(3) + 3;
        let z_size = ctx.random.next_int_bounded(3) + 3;
        let down = ctx.random.next_int_bounded(3) + 1;
        for x in 0..=x_size {
            for y in 0..=y_size {
                for z in 0..=z_size {
                    let pos = origin.offset(x, y - down, z);
                    let x_edge = x == 0 || x == x_size;
                    let y_edge = y == 0 || y == y_size;
                    let z_edge = z == 0 || z == z_size;
                    if (x_edge && y_edge) || (z_edge && y_edge) || (x_edge && z_edge) {
                        continue;
                    }
                    if !(x_edge || y_edge || z_edge) {
                        continue;
                    }
                    if ctx.random.next_float() < 0.1 {
                        continue;
                    }
                    self.blocks
                        .place_coral_block(ctx.level, ctx.random, pos, coral);
                }
            }
        }
        true
    }
}
