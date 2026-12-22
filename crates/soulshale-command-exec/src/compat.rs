//! 1.21.1 compatibility names for command code written against newer releases.

pub mod registry {
    pub use soulshale_data::names::registry::*;
    pub const LOOT_TABLE: &str = "minecraft:loot_table";
    pub const PREDICATE: &str = "minecraft:predicate";
    pub const ITEM_MODIFIER: &str = "minecraft:item_modifier";
    pub const CONTEXT_INT_PROVIDER: &str = "minecraft:context_int_provider";
    pub const CONTEXT_FLOAT_PROVIDER: &str = "minecraft:context_float_provider";
    pub const SLOT_SOURCE: &str = "minecraft:slot_source";
    pub const ADVANCEMENT: &str = "minecraft:advancement";
    pub const TEST_INSTANCE: &str = "minecraft:test_instance";
    pub const TEST_ENVIRONMENT: &str = "minecraft:test_environment";
    pub const TIMELINE: &str = "minecraft:timeline";
    pub const WORLD_CLOCK: &str = "minecraft:world_clock";
    pub const RECIPE: &str = "minecraft:recipe";
    pub const BLOCK_TRANSFORMER: &str = "minecraft:block_transformer";
}

pub mod data_component_type {
    pub use soulshale_data::names::data_component_type::*;
    pub const DAMAGE_TYPE: &str = "minecraft:damage_type";
    pub const VILLAGER_VARIANT: &str = "minecraft:villager/variant";
}

pub mod command_argument_type {
    pub use soulshale_data::names::command_argument_type::*;
    pub const DIALOG: &str = "minecraft:dialog";
}

pub mod test_environment_definition_type {
    pub const ALL_OF: &str = "minecraft:all_of";
    pub const CLOCK_TIME: &str = "minecraft:clock_time";
    pub const DIFFICULTY: &str = "minecraft:difficulty";
    pub const FUNCTION: &str = "minecraft:function";
    pub const GAME_RULES: &str = "minecraft:game_rules";
    pub const TIMELINE_ATTRIBUTES: &str = "minecraft:timeline_attributes";
    pub const WEATHER: &str = "minecraft:weather";
}

pub mod test_instance_type {
    pub const BLOCK_BASED: &str = "minecraft:block_based";
}

pub mod slot_source_type {
    pub const GROUP: &str = "minecraft:group";
    pub const FILTERED: &str = "minecraft:filtered";
    pub const LIMIT_SLOTS: &str = "minecraft:limit_slots";
    pub const SLOT_RANGE: &str = "minecraft:slot_range";
    pub const CONTENTS: &str = "minecraft:contents";
    pub const EMPTY: &str = "minecraft:empty";
}

pub mod context_key_set {
    pub const COMMAND_COMPUTE_DEFAULT: &str = "minecraft:command_compute_default";
    pub const COMMAND_COMPUTE_POSITION: &str = "minecraft:command_compute_position";
    pub const COMMAND_COMPUTE_ENTITY: &str = "minecraft:command_compute_entity";
}

pub mod command_suggestion_type {
    pub const SUMMONABLE_ENTITIES: &str = "minecraft:summonable_entities";
    pub const AVAILABLE_SOUNDS: &str = "minecraft:available_sounds";
    pub const POST_EFFECTS: &str = "minecraft:post_effects";
}

pub mod permission_check_type {
    pub const ALWAYS_PASS: &str = "minecraft:always_pass";
}

pub mod dispense_behavior {
    pub const DEFAULT: &str = "default";
}

pub mod world_clock {
    pub const OVERWORLD: &str = "minecraft:overworld";
}

pub mod timeline {
    pub const DAY: &str = "minecraft:day";
    pub const MOON: &str = "minecraft:moon";
    pub const EARLY_GAME: &str = "minecraft:early_game";
}

pub mod block_ids {
    pub use soulshale_data::block::ids::*;
    pub const TEST_INSTANCE_BLOCK: soulshale_data::block::BlockId =
        soulshale_data::block::BlockId(u16::MAX);
}
