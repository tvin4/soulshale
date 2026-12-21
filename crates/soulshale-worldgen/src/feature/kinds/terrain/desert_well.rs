//! `desert_well`: the sandstone well with water and two suspicious sand blocks (1.21.1).

use serde_json::Value;
use soulshale_base::jcast;
use soulshale_base::random::RandomSource;
use soulshale_base::{BlockPos, Direction};
use soulshale_data::block::{BlockState, ids};
use soulshale_data::names;
use soulshale_nbt::Tag;

use super::{HORIZONTAL, is};
use crate::Error;
use crate::feature::region::flags;
use crate::feature::{FeatureContext, FeatureParser, FeatureType};

/// `desert_well`.
#[derive(Debug)]
pub struct DesertWellFeature {
    sand: BlockState,
    sand_slab: BlockState,
    sandstone: BlockState,
    water: BlockState,
}

impl FeatureType for DesertWellFeature {
    fn parse(_json: &Value, _parser: &mut FeatureParser<'_>) -> Result<Self, Error> {
        Ok(Self {
            sand: ids::SAND.default_state(),
            sand_slab: ids::SANDSTONE_SLAB.default_state(),
            sandstone: ids::SANDSTONE.default_state(),
            water: ids::WATER.default_state(),
        })
    }

    fn place(&self, ctx: &mut FeatureContext<'_, '_>, origin: BlockPos) -> bool {
        let level = &mut *ctx.level;
        let mut origin = origin.relative(Direction::Up);
        while level.is_empty_block(origin) && origin.y > level.min_y() + 2 {
            origin = origin.relative(Direction::Down);
        }
        if !is(level.block(origin), ids::SAND) {
            return false;
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                if level.is_empty_block(origin.offset(dx, -1, dz))
                    && level.is_empty_block(origin.offset(dx, -2, dz))
                {
                    return false;
                }
            }
        }
        for y in -2..=0 {
            for x in -2..=2 {
                for z in -2..=2 {
                    level.set_block(origin.offset(x, y, z), self.sandstone, flags::CLIENTS);
                }
            }
        }
        level.set_block(origin, self.water, flags::CLIENTS);
        for direction in HORIZONTAL {
            level.set_block(origin.relative(direction), self.water, flags::CLIENTS);
        }
        let below = origin.relative(Direction::Down);
        level.set_block(below, self.sand, flags::CLIENTS);
        for direction in HORIZONTAL {
            level.set_block(below.relative(direction), self.sand, flags::CLIENTS);
        }
        for x in -2..=2 {
            for z in -2..=2 {
                if x == -2 || x == 2 || z == -2 || z == 2 {
                    level.set_block(origin.offset(x, 1, z), self.sandstone, flags::CLIENTS);
                }
            }
        }
        for (x, z) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
            level.set_block(origin.offset(x, 1, z), self.sand_slab, flags::CLIENTS);
        }
        for x in -1..=1 {
            for z in -1..=1 {
                let state = if x == 0 && z == 0 {
                    self.sandstone
                } else {
                    self.sand_slab
                };
                level.set_block(origin.offset(x, 4, z), state, flags::CLIENTS);
            }
        }
        for y in 1..=3 {
            level.set_block(origin.offset(-1, y, -1), self.sandstone, flags::CLIENTS);
            level.set_block(origin.offset(-1, y, 1), self.sandstone, flags::CLIENTS);
            level.set_block(origin.offset(1, y, -1), self.sandstone, flags::CLIENTS);
            level.set_block(origin.offset(1, y, 1), self.sandstone, flags::CLIENTS);
        }
        let positions = [
            origin,
            origin.relative(Direction::East),
            origin.relative(Direction::South),
            origin.relative(Direction::West),
            origin.relative(Direction::North),
        ];
        let random = &mut *ctx.random;
        let first = positions[jcast::index(random.next_int_bounded(5))].relative(Direction::Down);
        place_sus_sand(level, first);
        let random = &mut *ctx.random;
        let second = positions[jcast::index(random.next_int_bounded(5))].relative(Direction::Down);
        place_sus_sand(level, second.relative(Direction::Down));
        true
    }
}

/// `placeSusSand(level, pos)`: suspicious sand with the desert well archaeology loot table.
fn place_sus_sand(level: &mut crate::feature::region::WorldGenRegion<'_>, pos: BlockPos) {
    level.set_block(pos, ids::SUSPICIOUS_SAND.default_state(), flags::ALL);
    if let Some(tag) = level.block_entity_mut(pos) {
        tag.insert(
            "LootTable",
            Tag::String(names::loot_table::ARCHAEOLOGY_DESERT_WELL.to_owned()),
        );
        tag.insert("LootTableSeed", Tag::Long(pos.as_long()));
    }
}
