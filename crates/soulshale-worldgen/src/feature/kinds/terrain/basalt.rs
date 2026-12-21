//! Basalt features of 1.21.1: `basalt_columns` and `basalt_pillar`.

use serde_json::Value;
use soulshale_base::random::RandomSource;
use soulshale_base::{BlockPos, Direction};
use soulshale_data::block::{BlockId, ids};

use super::is;
use crate::Error;
use crate::carver::providers::IntProvider;
use crate::feature::kinds::vegetation::util::dist_manhattan;
use crate::feature::region::{WorldGenRegion, flags};
use crate::feature::{FeatureContext, FeatureParser, FeatureType, field};

/// `BasaltColumnsFeature.CANNOT_PLACE_ON`.
const CANNOT_PLACE_ON: [BlockId; 10] = [
    ids::LAVA,
    ids::BEDROCK,
    ids::MAGMA_BLOCK,
    ids::SOUL_SAND,
    ids::NETHER_BRICKS,
    ids::NETHER_BRICK_FENCE,
    ids::NETHER_BRICK_STAIRS,
    ids::NETHER_WART,
    ids::CHEST,
    ids::SPAWNER,
];

/// `basalt_columns`: a cluster of basalt columns lowering away from the centre.
#[derive(Debug)]
pub struct BasaltColumnsFeature {
    reach: IntProvider,
    height: IntProvider,
}

impl FeatureType for BasaltColumnsFeature {
    fn parse(json: &Value, _parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Ok(Self {
            reach: IntProvider::from_json_in_range(field(json, "reach")?, 1, 3)?,
            height: IntProvider::from_json_in_range(field(json, "height")?, 1, 10)?,
        })
    }

    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let sea_level = ctx.level.sea_level();
        let level = &mut *ctx.level;
        let random = &mut *ctx.random;
        if !Self::can_place_at(level, sea_level, origin) {
            return false;
        }
        let height = self.height.sample(random);
        let clustered = random.next_float() < 0.9;
        let spread = height.min(if clustered { 5 } else { 8 });
        let count = if clustered { 50 } else { 15 };
        let mut placed = false;
        for _ in 0..count {
            let pos = BlockPos::new(
                origin.x - spread + random.next_int_bounded(2 * spread + 1),
                origin.y,
                origin.z - spread + random.next_int_bounded(2 * spread + 1),
            );
            let remaining = height - dist_manhattan(pos, origin);
            if remaining >= 0 {
                let reach = self.reach.sample(random);
                placed |= Self::place_column(level, sea_level, pos, remaining, reach);
            }
        }
        placed
    }
}

impl BasaltColumnsFeature {
    /// `placeColumn(level, seaLevel, pos, height, reach)`.
    fn place_column(
        level: &mut WorldGenRegion<'_>,
        sea_level: i32,
        pos: BlockPos,
        height: i32,
        reach: i32,
    ) -> bool {
        let mut placed = false;
        for x in pos.x - reach..=pos.x + reach {
            for z in pos.z - reach..=pos.z + reach {
                let column = BlockPos::new(x, pos.y, z);
                let distance = dist_manhattan(column, pos);
                let surface = if Self::is_air_or_lava_ocean(level, sea_level, column) {
                    Self::find_surface(level, sea_level, column, distance)
                } else {
                    Self::find_air(level, column, distance)
                };
                let Some(surface) = surface else {
                    continue;
                };
                let mut y = height - distance / 2;
                let mut cursor = surface;
                while y >= 0 {
                    if Self::is_air_or_lava_ocean(level, sea_level, cursor) {
                        level.set_block(cursor, ids::BASALT.default_state(), flags::ALL);
                        cursor = cursor.relative(Direction::Up);
                        placed = true;
                    } else if is(level.block(cursor), ids::BASALT) {
                        cursor = cursor.relative(Direction::Up);
                    } else {
                        break;
                    }
                    y -= 1;
                }
            }
        }
        placed
    }

    /// `findSurface(level, seaLevel, pos, maxSearchRange)`.
    fn find_surface(
        level: &WorldGenRegion<'_>,
        sea_level: i32,
        mut pos: BlockPos,
        mut steps: i32,
    ) -> Option<BlockPos> {
        while pos.y > level.min_y() + 1 && steps > 0 {
            steps -= 1;
            if Self::can_place_at(level, sea_level, pos) {
                return Some(pos);
            }
            pos = pos.relative(Direction::Down);
        }
        None
    }

    /// `canPlaceAt(level, seaLevel, pos)`.
    fn can_place_at(level: &WorldGenRegion<'_>, sea_level: i32, pos: BlockPos) -> bool {
        if !Self::is_air_or_lava_ocean(level, sea_level, pos) {
            return false;
        }
        let below = level.block(pos.relative(Direction::Down));
        !below.is_air() && !CANNOT_PLACE_ON.contains(&below.block())
    }

    /// `findAir(level, pos, maxSearchRange)`.
    fn find_air(
        level: &WorldGenRegion<'_>,
        mut pos: BlockPos,
        mut steps: i32,
    ) -> Option<BlockPos> {
        while pos.y < level.min_y() + level.height() && steps > 0 {
            steps -= 1;
            let state = level.block(pos);
            if CANNOT_PLACE_ON.contains(&state.block()) {
                return None;
            }
            if state.is_air() {
                return Some(pos);
            }
            pos = pos.relative(Direction::Up);
        }
        None
    }

    /// `isAirOrLavaOcean(level, seaLevel, pos)`.
    fn is_air_or_lava_ocean(level: &WorldGenRegion<'_>, sea_level: i32, pos: BlockPos) -> bool {
        let state = level.block(pos);
        state.is_air() || (is(state, ids::LAVA) && pos.y <= sea_level)
    }
}

/// `basalt_pillar`: a pillar hanging down from the block above `origin`.
#[derive(Debug)]
pub struct BasaltPillarFeature;

impl FeatureType for BasaltPillarFeature {
    fn parse(_json: &Value, _parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Ok(Self)
    }

    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let level = &mut *ctx.level;
        let random = &mut *ctx.random;
        if !level.is_empty_block(origin) || level.is_empty_block(origin.relative(Direction::Up)) {
            return false;
        }
        let basalt = ids::BASALT.default_state();
        let mut pos = origin;
        let mut north = true;
        let mut south = true;
        let mut west = true;
        let mut east = true;
        while level.is_empty_block(pos) {
            if level.is_outside_build_height(pos.y) {
                return true;
            }
            level.set_block(pos, basalt, flags::CLIENTS);
            north = north && Self::place_hang_off(level, random, pos.relative(Direction::North));
            south = south && Self::place_hang_off(level, random, pos.relative(Direction::South));
            west = west && Self::place_hang_off(level, random, pos.relative(Direction::West));
            east = east && Self::place_hang_off(level, random, pos.relative(Direction::East));
            pos = pos.relative(Direction::Down);
        }
        pos = pos.relative(Direction::Up);
        Self::place_base_hang_off(level, random, pos.relative(Direction::North));
        Self::place_base_hang_off(level, random, pos.relative(Direction::South));
        Self::place_base_hang_off(level, random, pos.relative(Direction::West));
        Self::place_base_hang_off(level, random, pos.relative(Direction::East));
        pos = pos.relative(Direction::Down);
        for dx in -3..4i32 {
            for dz in -3..4i32 {
                let chance = dx.abs() * dz.abs();
                if random.next_int_bounded(10) >= 10 - chance {
                    continue;
                }
                let mut cursor = pos.offset(dx, 0, dz);
                let mut tries = 3;
                while level.is_empty_block(cursor.relative(Direction::Down)) && tries > 0 {
                    cursor = cursor.relative(Direction::Down);
                    tries -= 1;
                }
                if !level.is_empty_block(cursor.relative(Direction::Down)) {
                    level.set_block(cursor, basalt, flags::CLIENTS);
                }
            }
        }
        true
    }
}

impl BasaltPillarFeature {
    /// `placeHangOff(level, random, pos)`.
    fn place_hang_off<R: RandomSource>(
        level: &mut WorldGenRegion<'_>,
        random: &mut R,
        pos: BlockPos,
    ) -> bool {
        if random.next_int_bounded(10) != 0 {
            level.set_block(pos, ids::BASALT.default_state(), flags::CLIENTS);
            true
        } else {
            false
        }
    }

    /// `placeBaseHangOff(level, random, pos)`.
    fn place_base_hang_off<R: RandomSource>(
        level: &mut WorldGenRegion<'_>,
        random: &mut R,
        pos: BlockPos,
    ) {
        if random.next_boolean() {
            level.set_block(pos, ids::BASALT.default_state(), flags::CLIENTS);
        }
    }
}

