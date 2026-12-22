//! 1.21.1 compatibility names for server code written against newer releases.

pub mod registry {
    pub use soulshale_data::names::registry::*;
    pub const SULFUR_CUBE_ARCHETYPE: &str = "minecraft:sulfur_cube_archetype";
    pub const WORLDGEN_BLOCK_STATE_PROVIDER: &str = "minecraft:worldgen/block_state_provider";
    pub const BLOCK_TRANSFORMER: &str = "minecraft:block_transformer";
    pub const TRIAL_SPAWNER: &str = "minecraft:trial_spawner";
    pub const WORLD_CLOCK: &str = "minecraft:world_clock";
    pub const TIMELINE: &str = "minecraft:timeline";
    pub const VILLAGER_TRADE: &str = "minecraft:villager_trade";
    pub const TRADE_SET: &str = "minecraft:trade_set";
    pub const DIALOG: &str = "minecraft:dialog";
}

pub mod environment_attribute {
    pub const GAMEPLAY_BED_RULE: &str = "minecraft:gameplay/bed_rule";
    pub const GAMEPLAY_CAN_PILLAGER_PATROL_SPAWN: &str =
        "minecraft:gameplay/can_pillager_patrol_spawn";
    pub const GAMEPLAY_CREATURE_WORLD_GEN_SPAWN_PROBABILITY: &str =
        "minecraft:gameplay/creature_world_gen_spawn_probability";
    pub const GAMEPLAY_FAST_LAVA: &str = "minecraft:gameplay/fast_lava";
    pub const GAMEPLAY_INCREASED_FIRE_BURNOUT: &str = "minecraft:gameplay/increased_fire_burnout";
    pub const GAMEPLAY_NATURAL_MOB_SPAWNS: &str = "minecraft:gameplay/natural_mob_spawns";
    pub const GAMEPLAY_PIGLINS_ZOMBIFY: &str = "minecraft:gameplay/piglins_zombify";
    pub const GAMEPLAY_RESPAWN_ANCHOR_WORKS: &str = "minecraft:gameplay/respawn_anchor_works";
    pub const GAMEPLAY_SNOW_GOLEM_MELTS: &str = "minecraft:gameplay/snow_golem_melts";
    pub const GAMEPLAY_STRAW_BED_RULE: &str = "minecraft:gameplay/straw_bed_rule";
    pub const GAMEPLAY_WATER_EVAPORATES: &str = "minecraft:gameplay/water_evaporates";
    pub const VISUAL_CLOUD_COLOR: &str = "minecraft:visual/cloud_color";
    pub const VISUAL_CLOUD_HEIGHT: &str = "minecraft:visual/cloud_height";
}

pub mod timeline {
    pub const DAY: &str = "minecraft:day";
    pub const MOON: &str = "minecraft:moon";
}

pub mod debug_subscription {
    pub const RAIDS: &str = "raids";
}

pub mod context_int_provider_type {
    pub const CONSTANT: &str = "minecraft:constant";
}

pub mod dispense_behavior {
    pub const DEFAULT: &str = "default";
}

pub mod entity_sub_predicate_type {
    pub const ENTITY_TYPE: &str = "minecraft:entity_type";
}
