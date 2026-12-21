//! Compatibility name constants for 1.21.1: re-exports the generated names of the pinned
//! data and names the 26.x-only entries used by shared code paths with their own ids (which
//! 1.21.1 data packs never use).

pub mod data_component_type {
    pub use soulshale_data::names::data_component_type::*;
    pub const ADDITIONAL_TRADE_COST: &str = "minecraft:additional_trade_cost";
    pub const CHICKEN_VARIANT: &str = "minecraft:chicken/variant";
    pub const COW_VARIANT: &str = "minecraft:cow/variant";
    pub const PIG_VARIANT: &str = "minecraft:pig/variant";
    pub const MOOSHROOM_VARIANT: &str = "minecraft:mooshroom/variant";
    pub const SHEEP_COLOR: &str = "minecraft:sheep/color";
    pub const VILLAGER_VARIANT: &str = "minecraft:villager/variant";
    pub const TOOLTIP_DISPLAY: &str = "minecraft:tooltip_display";
}

pub mod dialog_action_type {
    pub const CUSTOM: &str = "minecraft:custom";
}

pub mod enchantment_effect_component_type {
    pub use soulshale_data::names::enchantment_effect_component_type::*;
    pub const POST_PIERCING_ATTACK: &str = "minecraft:post_piercing_attack";
    pub const PROVIDES_TRIM_MATERIAL: &str = "minecraft:provides_trim_material";
}

pub mod entity_sub_predicate_type {
    pub use soulshale_data::names::entity_sub_predicate_type::*;
    pub const COMPONENTS: &str = "minecraft:components";
    pub const DISTANCE: &str = "minecraft:distance";
    pub const EFFECTS: &str = "minecraft:effects";
    pub const ENTITY_TAGS: &str = "minecraft:entity_tags";
    pub const ENTITY_TYPE: &str = "minecraft:entity_type";
    pub const EQUIPMENT: &str = "minecraft:equipment";
    pub const FLAGS: &str = "minecraft:flags";
    pub const LOCATION: &str = "minecraft:location";
    pub const MOVEMENT: &str = "minecraft:movement";
    pub const MOVEMENT_AFFECTED_BY: &str = "minecraft:movement_affected_by";
    pub const NBT: &str = "minecraft:nbt";
    pub const PASSENGER: &str = "minecraft:passenger";
    pub const PERIODIC_TICK: &str = "minecraft:periodic_tick";
    pub const PREDICATES: &str = "minecraft:predicates";
    pub const SLOTS: &str = "minecraft:slots";
    pub const STEPPING_ON: &str = "minecraft:stepping_on";
    pub const TARGETED_ENTITY: &str = "minecraft:targeted_entity";
    pub const TEAM: &str = "minecraft:team";
    pub const TYPE_SPECIFIC_CUBE_MOB: &str = "minecraft:type_specific/cube_mob";
    pub const TYPE_SPECIFIC_FISHING_HOOK: &str = "minecraft:type_specific/fishing_hook";
    pub const TYPE_SPECIFIC_LIGHTNING: &str = "minecraft:type_specific/lightning";
    pub const TYPE_SPECIFIC_PLAYER: &str = "minecraft:type_specific/player";
    pub const TYPE_SPECIFIC_RAIDER: &str = "minecraft:type_specific/raider";
    pub const TYPE_SPECIFIC_SHEEP: &str = "minecraft:type_specific/sheep";
    pub const VEHICLE: &str = "minecraft:vehicle";
}

pub mod loot_condition_type {
    pub use soulshale_data::names::loot_condition_type::*;
    pub const ENVIRONMENT_ATTRIBUTE_CHECK: &str = "minecraft:environment_attribute_check";
    pub const FLOAT_VALUE_CHECK: &str = "minecraft:float_value_check";
    pub const INT_VALUE_CHECK: &str = "minecraft:int_value_check";
    pub const MATCH_BLOCK: &str = "minecraft:match_block";
}

pub mod loot_function_type {
    pub use soulshale_data::names::loot_function_type::*;
    pub const DISCARD: &str = "minecraft:discard";
    pub const SET_RANDOM_DYES: &str = "minecraft:set_random_dyes";
    pub const SET_RANDOM_POTION: &str = "minecraft:set_random_potion";
}

pub mod predicate {
    pub const BLOCK_FAST_COOKING: &str = "minecraft:block_fast_cooking";
}

pub mod registry {
    pub use soulshale_data::names::registry::*;
    pub const CAT_SOUND_VARIANT: &str = "minecraft:cat_sound_variant";
    pub const CHICKEN_SOUND_VARIANT: &str = "minecraft:chicken_sound_variant";
    pub const CHICKEN_VARIANT: &str = "minecraft:chicken_variant";
    pub const CONTEXT_FLOAT_PROVIDER: &str = "minecraft:context_float_provider";
    pub const CONTEXT_INT_PROVIDER: &str = "minecraft:context_int_provider";
    pub const COW_SOUND_VARIANT: &str = "minecraft:cow_sound_variant";
    pub const COW_VARIANT: &str = "minecraft:cow_variant";
    pub const ITEM_MODIFIER: &str = "minecraft:item_modifier";
    pub const LOOT_TABLE: &str = "minecraft:loot_table";
    pub const PIG_SOUND_VARIANT: &str = "minecraft:pig_sound_variant";
    pub const PIG_VARIANT: &str = "minecraft:pig_variant";
    pub const PREDICATE: &str = "minecraft:predicate";
    pub const RECIPE: &str = "minecraft:recipe";
    pub const SLOT_SOURCE: &str = "minecraft:slot_source";
    pub const TRADE_SET: &str = "minecraft:trade_set";
    pub const VILLAGER_TRADE: &str = "minecraft:villager_trade";
    pub const WOLF_SOUND_VARIANT: &str = "minecraft:wolf_sound_variant";
    pub const ZOMBIE_NAUTILUS_VARIANT: &str = "minecraft:zombie_nautilus_variant";
}

pub mod sound_event {
    pub use soulshale_data::names::sound_event::*;
    pub const ENTITY_SULFUR_CUBE_REGULAR_HIT: &str = "minecraft:entity.sulfur_cube.regular_hit";
    pub const ENTITY_SULFUR_CUBE_REGULAR_PUSH: &str = "minecraft:entity.sulfur_cube.regular_push";
}

pub mod trim_material {
    pub use soulshale_data::names::trim_material::*;
    pub const RESIN: &str = "minecraft:resin";
}

pub mod recipe {
    pub const STONECUTTER: &str = "minecraft:stonecutter";
}

pub mod recipe_book_category {
    pub const BLAST_FURNACE_BLOCKS: &str = "minecraft:blast_furnace_blocks";
    pub const BLAST_FURNACE_MISC: &str = "minecraft:blast_furnace_misc";
    pub const CRAFTING_BUILDING_BLOCKS: &str = "minecraft:crafting_building_blocks";
    pub const CRAFTING_EQUIPMENT: &str = "minecraft:crafting_equipment";
    pub const CRAFTING_MISC: &str = "minecraft:crafting_misc";
    pub const CRAFTING_REDSTONE: &str = "minecraft:crafting_redstone";
    pub const FURNACE_BLOCKS: &str = "minecraft:furnace_blocks";
    pub const FURNACE_FOOD: &str = "minecraft:furnace_food";
    pub const FURNACE_MISC: &str = "minecraft:furnace_misc";
    pub const SMITHING: &str = "minecraft:smithing";
    pub const SMOKER_FOOD: &str = "minecraft:smoker_food";
}

pub mod context_key_set {
    pub const CHEST: &str = "minecraft:chest";
    pub const COMMAND_COMPUTE_DEFAULT: &str = "minecraft:command_compute_default";
    pub const COMMAND_COMPUTE_ENTITY: &str = "minecraft:command_compute_entity";
    pub const COMMAND_COMPUTE_POSITION: &str = "minecraft:command_compute_position";
    pub const COMMAND_MODIFIER: &str = "minecraft:command_modifier";
    pub const COMMAND_PREDICATE: &str = "minecraft:command_predicate";
    pub const EMPTY: &str = "minecraft:empty";
    pub const FISHING: &str = "minecraft:fishing";
}

pub mod context_int_provider {
    pub const COOKING_TIME_BAMBOO: &str = "minecraft:cooking_time_bamboo";
    pub const COOKING_TIME_BLAZE_ROD: &str = "minecraft:cooking_time_blaze_rod";
    pub const COOKING_TIME_BOATS: &str = "minecraft:cooking_time_boats";
    pub const COOKING_TIME_COAL: &str = "minecraft:cooking_time_coal";
    pub const COOKING_TIME_COAL_BLOCK: &str = "minecraft:cooking_time_coal_block";
    pub const COOKING_TIME_DRIED_KELP_BLOCK: &str = "minecraft:cooking_time_dried_kelp_block";
    pub const COOKING_TIME_DRY_PLANTS: &str = "minecraft:cooking_time_dry_plants";
    pub const COOKING_TIME_HANGING_SIGNS: &str = "minecraft:cooking_time_hanging_signs";
    pub const COOKING_TIME_LAVA_BUCKET: &str = "minecraft:cooking_time_lava_bucket";
    pub const COOKING_TIME_ROOTS: &str = "minecraft:cooking_time_roots";
    pub const COOKING_TIME_WOOD_BLOCKS: &str = "minecraft:cooking_time_wood_blocks";
    pub const COOKING_TIME_WOOD_ITEMS_EXTRA_SMALL: &str =
        "minecraft:cooking_time_wood_items_extra_small";
    pub const COOKING_TIME_WOOD_ITEMS_LARGE: &str = "minecraft:cooking_time_wood_items_large";
    pub const COOKING_TIME_WOOD_ITEMS_SMALL: &str = "minecraft:cooking_time_wood_items_small";
    pub const COOKING_TIME_WOOD_SLABS: &str = "minecraft:cooking_time_wood_slabs";
    pub const COOKING_TIME_WOOL: &str = "minecraft:cooking_time_wool";
    pub const COOKING_TIME_WOOL_CARPETS: &str = "minecraft:cooking_time_wool_carpets";
    pub const COOKING_TIME_WOOL_SLABS: &str = "minecraft:cooking_time_wool_slabs";
}

pub mod context_float_provider {
    pub const COOKING_SPEED_DEFAULT: &str = "minecraft:cooking_speed_default";
}

pub mod context_int_provider_type {
    pub const BINOMIAL: &str = "minecraft:binomial";
    pub const CONDITIONAL: &str = "minecraft:conditional";
    pub const CONSTANT: &str = "minecraft:constant";
    pub const DIV: &str = "minecraft:div";
    pub const FLOOR_DIV: &str = "minecraft:floor_div";
    pub const FLOOR_MOD: &str = "minecraft:floor_mod";
    pub const FROM_FLOAT: &str = "minecraft:from_float";
    pub const NUMBER_DISPATCHER: &str = "minecraft:number_dispatcher";
    pub const SCORE: &str = "minecraft:score";
    pub const UNIFORM: &str = "minecraft:uniform";
    pub const WEIGHTED_LIST: &str = "minecraft:weighted_list";
}

pub mod context_float_provider_type {
    pub const ABS: &str = "minecraft:abs";
    pub const ADD: &str = "minecraft:add";
    pub const AVG: &str = "minecraft:avg";
    pub const CEIL: &str = "minecraft:ceil";
    pub const CONDITIONAL: &str = "minecraft:conditional";
    pub const CONSTANT: &str = "minecraft:constant";
    pub const COS: &str = "minecraft:cos";
    pub const DIV: &str = "minecraft:div";
    pub const ENCHANTMENT_LEVEL: &str = "minecraft:enchantment_level";
    pub const ENVIRONMENT_ATTRIBUTE: &str = "minecraft:environment_attribute";
    pub const FLOOR: &str = "minecraft:floor";
    pub const FROM_INT: &str = "minecraft:from_int";
    pub const LENGTH: &str = "minecraft:length";
    pub const MAX: &str = "minecraft:max";
    pub const MIN: &str = "minecraft:min";
    pub const MOD: &str = "minecraft:mod";
    pub const MUL: &str = "minecraft:mul";
    pub const NEGATE: &str = "minecraft:negate";
    pub const NUMBER_DISPATCHER: &str = "minecraft:number_dispatcher";
    pub const POW: &str = "minecraft:pow";
    pub const ROUND: &str = "minecraft:round";
    pub const SIN: &str = "minecraft:sin";
    pub const SQRT: &str = "minecraft:sqrt";
    pub const STORAGE: &str = "minecraft:storage";
    pub const SUB: &str = "minecraft:sub";
    pub const TRUNCATE: &str = "minecraft:truncate";
    pub const UNIFORM: &str = "minecraft:uniform";
    pub const WEIGHTED_LIST: &str = "minecraft:weighted_list";
}
