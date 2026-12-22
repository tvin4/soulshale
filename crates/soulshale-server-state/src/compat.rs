//! Names of the 26.x registries 1.21.1 does not have; 1.21.1 data packs never contain
//! them, so the branches that read them find nothing.

pub mod environment_attribute {
    pub const GAMEPLAY_SKY_LIGHT_LEVEL: &str = "minecraft:gameplay/sky_light_level";
    pub const GAMEPLAY_NETHER_PORTAL_SPAWNS_PIGLIN: &str =
        "minecraft:gameplay/nether_portal_spawns_piglin";
    pub const GAMEPLAY_CAN_START_RAID: &str = "minecraft:gameplay/can_start_raid";
    pub const GAMEPLAY_PIGLINS_ZOMBIFY: &str = "minecraft:gameplay/piglins_zombify";
}

pub mod timeline {
    pub const DAY: &str = "minecraft:day";
    pub const MOON: &str = "minecraft:moon";
    pub const EARLY_GAME: &str = "minecraft:early_game";
}

pub mod test_environment_definition_type {
    pub const GAME_RULES: &str = "minecraft:game_rules";
    pub const WEATHER: &str = "minecraft:weather";
}

pub mod world_clock {
    pub const OVERWORLD: &str = "minecraft:overworld";
}

pub mod game_rule {
    pub const MAX_MINECART_SPEED: &str = "max_minecart_speed";
}

pub mod registry {
    pub const WORLD_CLOCK: &str = "minecraft:world_clock";
    pub const TIMELINE: &str = "minecraft:timeline";
}
