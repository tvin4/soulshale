//! Names of the 1.21.1 data that the gameplay code still spells with the names of newer
//! releases. Existing 1.21.1 entries are re-exported; a name 1.21.1 does not have is
//! kept as its id so the branches that only run on newer content stay compiled (no 1.21.1
//! data pack or world contains those entries).

pub mod item {
    pub use soulshale_data::names::item::*;
    pub const BLUE_EGG: &str = "minecraft:blue_egg";
    pub const BROWN_EGG: &str = "minecraft:brown_egg";
    pub const CLOSED_EYEBLOSSOM: &str = "minecraft:closed_eyeblossom";
    pub const COPPER_BOOTS: &str = "minecraft:copper_boots";
    pub const COPPER_CHESTPLATE: &str = "minecraft:copper_chestplate";
    pub const COPPER_HELMET: &str = "minecraft:copper_helmet";
    pub const COPPER_LEGGINGS: &str = "minecraft:copper_leggings";
    pub const GOLDEN_DANDELION: &str = "minecraft:golden_dandelion";
    pub const GOLDEN_SPEAR: &str = "minecraft:golden_spear";
    pub const ICE_BALL: &str = "minecraft:ice_ball";
    pub const IRON_SPEAR: &str = "minecraft:iron_spear";
    pub const OPEN_EYEBLOSSOM: &str = "minecraft:open_eyeblossom";
    pub const SULFUR_CUBE_BUCKET: &str = "minecraft:sulfur_cube_bucket";
    pub const TEST_BLOCK: &str = "minecraft:test_block";
}

pub mod sound_event {
    pub use soulshale_data::names::sound_event::*;
    pub const BLOCK_SHELF_MUSHROOM_BOUNCE: &str = "minecraft:block.shelf_mushroom_bounce";
    pub const ENTITY_BABY_CHICKEN_STEP: &str = "minecraft:entity.baby_chicken_step";
    pub const ENTITY_BABY_HORSE_AMBIENT: &str = "minecraft:entity.baby_horse_ambient";
    pub const ENTITY_BABY_HORSE_ANGRY: &str = "minecraft:entity.baby_horse_angry";
    pub const ENTITY_BABY_HORSE_BREATHE: &str = "minecraft:entity.baby_horse_breathe";
    pub const ENTITY_BABY_HORSE_DEATH: &str = "minecraft:entity.baby_horse_death";
    pub const ENTITY_BABY_HORSE_EAT: &str = "minecraft:entity.baby_horse_eat";
    pub const ENTITY_BABY_HORSE_HURT: &str = "minecraft:entity.baby_horse_hurt";
    pub const ENTITY_BABY_HORSE_LAND: &str = "minecraft:entity.baby_horse_land";
    pub const ENTITY_BABY_HORSE_STEP: &str = "minecraft:entity.baby_horse_step";
    pub const ENTITY_BABY_NAUTILUS_AMBIENT: &str = "minecraft:entity.baby_nautilus_ambient";
    pub const ENTITY_BABY_NAUTILUS_AMBIENT_LAND: &str = "minecraft:entity.baby_nautilus_ambient_land";
    pub const ENTITY_BABY_NAUTILUS_DEATH: &str = "minecraft:entity.baby_nautilus_death";
    pub const ENTITY_BABY_NAUTILUS_DEATH_LAND: &str = "minecraft:entity.baby_nautilus_death_land";
    pub const ENTITY_BABY_NAUTILUS_EAT: &str = "minecraft:entity.baby_nautilus_eat";
    pub const ENTITY_BABY_NAUTILUS_HURT: &str = "minecraft:entity.baby_nautilus_hurt";
    pub const ENTITY_BABY_NAUTILUS_HURT_LAND: &str = "minecraft:entity.baby_nautilus_hurt_land";
    pub const ENTITY_BABY_NAUTILUS_SWIM: &str = "minecraft:entity.baby_nautilus_swim";
    pub const ENTITY_BABY_PIG_STEP: &str = "minecraft:entity.baby_pig_step";
    pub const ENTITY_BABY_WOLF_STEP: &str = "minecraft:entity.baby_wolf_step";
    pub const ENTITY_CAMEL_HUSK_AMBIENT: &str = "minecraft:entity.camel_husk_ambient";
    pub const ENTITY_CAMEL_HUSK_DASH: &str = "minecraft:entity.camel_husk_dash";
    pub const ENTITY_CAMEL_HUSK_DASH_READY: &str = "minecraft:entity.camel_husk_dash_ready";
    pub const ENTITY_CAMEL_HUSK_DEATH: &str = "minecraft:entity.camel_husk_death";
    pub const ENTITY_CAMEL_HUSK_EAT: &str = "minecraft:entity.camel_husk_eat";
    pub const ENTITY_CAMEL_HUSK_HURT: &str = "minecraft:entity.camel_husk_hurt";
    pub const ENTITY_CAMEL_HUSK_SADDLE: &str = "minecraft:entity.camel_husk_saddle";
    pub const ENTITY_CAMEL_HUSK_SIT: &str = "minecraft:entity.camel_husk_sit";
    pub const ENTITY_CAMEL_HUSK_STAND: &str = "minecraft:entity.camel_husk_stand";
    pub const ENTITY_CAMEL_HUSK_STEP: &str = "minecraft:entity.camel_husk_step";
    pub const ENTITY_CAMEL_HUSK_STEP_SAND: &str = "minecraft:entity.camel_husk_step_sand";
    pub const ENTITY_COPPER_GOLEM_BECOME_STATUE: &str = "minecraft:entity.copper_golem_become_statue";
    pub const ENTITY_COPPER_GOLEM_DEATH: &str = "minecraft:entity.copper_golem_death";
    pub const ENTITY_COPPER_GOLEM_HURT: &str = "minecraft:entity.copper_golem_hurt";
    pub const ENTITY_COPPER_GOLEM_ITEM_DROP: &str = "minecraft:entity.copper_golem_item_drop";
    pub const ENTITY_COPPER_GOLEM_ITEM_NO_DROP: &str = "minecraft:entity.copper_golem_item_no_drop";
    pub const ENTITY_COPPER_GOLEM_NO_ITEM_GET: &str = "minecraft:entity.copper_golem_no_item_get";
    pub const ENTITY_COPPER_GOLEM_NO_ITEM_NO_GET: &str = "minecraft:entity.copper_golem_no_item_no_get";
    pub const ENTITY_COPPER_GOLEM_OXIDIZED_DEATH: &str = "minecraft:entity.copper_golem_oxidized_death";
    pub const ENTITY_COPPER_GOLEM_OXIDIZED_HURT: &str = "minecraft:entity.copper_golem_oxidized_hurt";
    pub const ENTITY_COPPER_GOLEM_OXIDIZED_STEP: &str = "minecraft:entity.copper_golem_oxidized_step";
    pub const ENTITY_COPPER_GOLEM_SHEAR: &str = "minecraft:entity.copper_golem_shear";
    pub const ENTITY_COPPER_GOLEM_STEP: &str = "minecraft:entity.copper_golem_step";
    pub const ENTITY_COPPER_GOLEM_WEATHERED_DEATH: &str = "minecraft:entity.copper_golem_weathered_death";
    pub const ENTITY_COPPER_GOLEM_WEATHERED_HURT: &str = "minecraft:entity.copper_golem_weathered_hurt";
    pub const ENTITY_COPPER_GOLEM_WEATHERED_STEP: &str = "minecraft:entity.copper_golem_weathered_step";
    pub const ENTITY_COW_MOODY_STEP: &str = "minecraft:entity.cow_moody_step";
    pub const ENTITY_CREAKING_ACTIVATE: &str = "minecraft:entity.creaking_activate";
    pub const ENTITY_CREAKING_AMBIENT: &str = "minecraft:entity.creaking_ambient";
    pub const ENTITY_CREAKING_DEACTIVATE: &str = "minecraft:entity.creaking_deactivate";
    pub const ENTITY_CREAKING_FREEZE: &str = "minecraft:entity.creaking_freeze";
    pub const ENTITY_CREAKING_SPAWN: &str = "minecraft:entity.creaking_spawn";
    pub const ENTITY_CREAKING_STEP: &str = "minecraft:entity.creaking_step";
    pub const ENTITY_CREAKING_SWAY: &str = "minecraft:entity.creaking_sway";
    pub const ENTITY_CREAKING_TWITCH: &str = "minecraft:entity.creaking_twitch";
    pub const ENTITY_CREAKING_UNFREEZE: &str = "minecraft:entity.creaking_unfreeze";
    pub const ENTITY_CUSHION_BREAK: &str = "minecraft:entity.cushion_break";
    pub const ENTITY_CUSHION_GET_UP: &str = "minecraft:entity.cushion_get_up";
    pub const ENTITY_CUSHION_PLACE: &str = "minecraft:entity.cushion_place";
    pub const ENTITY_CUSHION_SIT: &str = "minecraft:entity.cushion_sit";
    pub const ENTITY_FROSTBITE_AMBIENT: &str = "minecraft:entity.frostbite_ambient";
    pub const ENTITY_FROSTBITE_DEATH: &str = "minecraft:entity.frostbite_death";
    pub const ENTITY_FROSTBITE_HURT: &str = "minecraft:entity.frostbite_hurt";
    pub const ENTITY_FROSTBITE_STEP: &str = "minecraft:entity.frostbite_step";
    pub const ENTITY_FROSTBITE_THROW: &str = "minecraft:entity.frostbite_throw";
    pub const ENTITY_GHASTLING_AMBIENT: &str = "minecraft:entity.ghastling_ambient";
    pub const ENTITY_GHASTLING_DEATH: &str = "minecraft:entity.ghastling_death";
    pub const ENTITY_GHASTLING_HURT: &str = "minecraft:entity.ghastling_hurt";
    pub const ENTITY_GHASTLING_SPAWN: &str = "minecraft:entity.ghastling_spawn";
    pub const ENTITY_HAPPY_GHAST_AMBIENT: &str = "minecraft:entity.happy_ghast_ambient";
    pub const ENTITY_HAPPY_GHAST_DEATH: &str = "minecraft:entity.happy_ghast_death";
    pub const ENTITY_HAPPY_GHAST_HARNESS_GOGGLES_DOWN: &str = "minecraft:entity.happy_ghast_harness_goggles_down";
    pub const ENTITY_HAPPY_GHAST_HARNESS_GOGGLES_UP: &str = "minecraft:entity.happy_ghast_harness_goggles_up";
    pub const ENTITY_HAPPY_GHAST_HURT: &str = "minecraft:entity.happy_ghast_hurt";
    pub const ENTITY_ICE_BALL_BREAK: &str = "minecraft:entity.ice_ball_break";
    pub const ENTITY_ICE_BALL_THROW: &str = "minecraft:entity.ice_ball_throw";
    pub const ENTITY_NAUTILUS_AMBIENT: &str = "minecraft:entity.nautilus_ambient";
    pub const ENTITY_NAUTILUS_AMBIENT_LAND: &str = "minecraft:entity.nautilus_ambient_land";
    pub const ENTITY_NAUTILUS_DASH: &str = "minecraft:entity.nautilus_dash";
    pub const ENTITY_NAUTILUS_DASH_LAND: &str = "minecraft:entity.nautilus_dash_land";
    pub const ENTITY_NAUTILUS_DASH_READY: &str = "minecraft:entity.nautilus_dash_ready";
    pub const ENTITY_NAUTILUS_DASH_READY_LAND: &str = "minecraft:entity.nautilus_dash_ready_land";
    pub const ENTITY_NAUTILUS_DEATH: &str = "minecraft:entity.nautilus_death";
    pub const ENTITY_NAUTILUS_DEATH_LAND: &str = "minecraft:entity.nautilus_death_land";
    pub const ENTITY_NAUTILUS_EAT: &str = "minecraft:entity.nautilus_eat";
    pub const ENTITY_NAUTILUS_HURT: &str = "minecraft:entity.nautilus_hurt";
    pub const ENTITY_NAUTILUS_HURT_LAND: &str = "minecraft:entity.nautilus_hurt_land";
    pub const ENTITY_NAUTILUS_SWIM: &str = "minecraft:entity.nautilus_swim";
    pub const ENTITY_PARCHED_STEP: &str = "minecraft:entity.parched_step";
    pub const ENTITY_PARROT_IMITATE_CAMEL_HUSK: &str = "minecraft:entity.parrot_imitate_camel_husk";
    pub const ENTITY_PARROT_IMITATE_CREAKING: &str = "minecraft:entity.parrot_imitate_creaking";
    pub const ENTITY_PARROT_IMITATE_FROSTBITE: &str = "minecraft:entity.parrot_imitate_frostbite";
    pub const ENTITY_PARROT_IMITATE_PARCHED: &str = "minecraft:entity.parrot_imitate_parched";
    pub const ENTITY_PARROT_IMITATE_ZOMBIE_HORSE: &str = "minecraft:entity.parrot_imitate_zombie_horse";
    pub const ENTITY_PARROT_IMITATE_ZOMBIE_NAUTILUS: &str = "minecraft:entity.parrot_imitate_zombie_nautilus";
    pub const ENTITY_PIG_EAT: &str = "minecraft:entity.pig_eat";
    pub const ENTITY_SMALL_SULFUR_CUBE_DEATH: &str = "minecraft:entity.small_sulfur_cube_death";
    pub const ENTITY_SMALL_SULFUR_CUBE_EAT: &str = "minecraft:entity.small_sulfur_cube_eat";
    pub const ENTITY_SMALL_SULFUR_CUBE_HURT: &str = "minecraft:entity.small_sulfur_cube_hurt";
    pub const ENTITY_SMALL_SULFUR_CUBE_JUMP: &str = "minecraft:entity.small_sulfur_cube_jump";
    pub const ENTITY_SMALL_SULFUR_CUBE_SQUISH: &str = "minecraft:entity.small_sulfur_cube_squish";
    pub const ENTITY_SULFUR_CUBE_ABSORB: &str = "minecraft:entity.sulfur_cube_absorb";
    pub const ENTITY_SULFUR_CUBE_BOUNCE: &str = "minecraft:entity.sulfur_cube_bounce";
    pub const ENTITY_SULFUR_CUBE_DEATH: &str = "minecraft:entity.sulfur_cube_death";
    pub const ENTITY_SULFUR_CUBE_EJECT: &str = "minecraft:entity.sulfur_cube_eject";
    pub const ENTITY_SULFUR_CUBE_HURT: &str = "minecraft:entity.sulfur_cube_hurt";
    pub const ENTITY_SULFUR_CUBE_JUMP: &str = "minecraft:entity.sulfur_cube_jump";
    pub const ENTITY_SULFUR_CUBE_SQUISH: &str = "minecraft:entity.sulfur_cube_squish";
    pub const ENTITY_ZOMBIE_HORSE_ANGRY: &str = "minecraft:entity.zombie_horse_angry";
    pub const ENTITY_ZOMBIE_HORSE_EAT: &str = "minecraft:entity.zombie_horse_eat";
    pub const ENTITY_ZOMBIE_NAUTILUS_AMBIENT: &str = "minecraft:entity.zombie_nautilus_ambient";
    pub const ENTITY_ZOMBIE_NAUTILUS_AMBIENT_LAND: &str = "minecraft:entity.zombie_nautilus_ambient_land";
    pub const ENTITY_ZOMBIE_NAUTILUS_DASH: &str = "minecraft:entity.zombie_nautilus_dash";
    pub const ENTITY_ZOMBIE_NAUTILUS_DASH_LAND: &str = "minecraft:entity.zombie_nautilus_dash_land";
    pub const ENTITY_ZOMBIE_NAUTILUS_DASH_READY: &str = "minecraft:entity.zombie_nautilus_dash_ready";
    pub const ENTITY_ZOMBIE_NAUTILUS_DASH_READY_LAND: &str = "minecraft:entity.zombie_nautilus_dash_ready_land";
    pub const ENTITY_ZOMBIE_NAUTILUS_DEATH: &str = "minecraft:entity.zombie_nautilus_death";
    pub const ENTITY_ZOMBIE_NAUTILUS_DEATH_LAND: &str = "minecraft:entity.zombie_nautilus_death_land";
    pub const ENTITY_ZOMBIE_NAUTILUS_EAT: &str = "minecraft:entity.zombie_nautilus_eat";
    pub const ENTITY_ZOMBIE_NAUTILUS_HURT: &str = "minecraft:entity.zombie_nautilus_hurt";
    pub const ENTITY_ZOMBIE_NAUTILUS_HURT_LAND: &str = "minecraft:entity.zombie_nautilus_hurt_land";
    pub const ENTITY_ZOMBIE_NAUTILUS_SWIM: &str = "minecraft:entity.zombie_nautilus_swim";
    pub const ITEM_BUCKET_FILL_SULFUR_CUBE: &str = "minecraft:item.bucket_fill_sulfur_cube";
    pub const ITEM_GOLDEN_DANDELION_UNUSE: &str = "minecraft:item.golden_dandelion_unuse";
    pub const ITEM_GOLDEN_DANDELION_USE: &str = "minecraft:item.golden_dandelion_use";
    pub const ITEM_LEAD_BREAK: &str = "minecraft:item.lead_break";
    pub const ITEM_LEAD_TIED: &str = "minecraft:item.lead_tied";
    pub const ITEM_LEAD_UNTIED: &str = "minecraft:item.lead_untied";
    pub const ITEM_NAUTILUS_SADDLE_EQUIP: &str = "minecraft:item.nautilus_saddle_equip";
    pub const ITEM_NAUTILUS_SADDLE_UNDERWATER_EQUIP: &str = "minecraft:item.nautilus_saddle_underwater_equip";
    pub const ITEM_SHEARS_SNIP: &str = "minecraft:item.shears_snip";
}

pub mod entity_type {
    pub use soulshale_data::names::entity_type::*;
    pub const CAMEL_HUSK: &str = "minecraft:camel_husk";
    pub const CREAKING: &str = "minecraft:creaking";
    pub const ICE_BALL: &str = "minecraft:ice_ball";
    pub const LINGERING_POTION: &str = "minecraft:lingering_potion";
    pub const MANNEQUIN: &str = "minecraft:mannequin";
    pub const PARCHED: &str = "minecraft:parched";
    pub const SPLASH_POTION: &str = "minecraft:splash_potion";
    pub const ZOMBIE_NAUTILUS: &str = "minecraft:zombie_nautilus";
}

pub mod attribute {
    pub use soulshale_data::names::attribute::*;
    pub const AIR_DRAG_MODIFIER: &str = "minecraft:air_drag_modifier";
    pub const ARMOR: &str = soulshale_data::names::attribute::GENERIC_ARMOR;
    pub const ARMOR_TOUGHNESS: &str = soulshale_data::names::attribute::GENERIC_ARMOR_TOUGHNESS;
    pub const ATTACK_DAMAGE: &str = soulshale_data::names::attribute::GENERIC_ATTACK_DAMAGE;
    pub const ATTACK_KNOCKBACK: &str = soulshale_data::names::attribute::GENERIC_ATTACK_KNOCKBACK;
    pub const ATTACK_SPEED: &str = soulshale_data::names::attribute::GENERIC_ATTACK_SPEED;
    pub const BLOCK_BREAK_SPEED: &str = soulshale_data::names::attribute::PLAYER_BLOCK_BREAK_SPEED;
    pub const BLOCK_INTERACTION_RANGE: &str = soulshale_data::names::attribute::PLAYER_BLOCK_INTERACTION_RANGE;
    pub const BOUNCINESS: &str = "minecraft:bounciness";
    pub const BURNING_TIME: &str = soulshale_data::names::attribute::GENERIC_BURNING_TIME;
    pub const ENTITY_INTERACTION_RANGE: &str = soulshale_data::names::attribute::PLAYER_ENTITY_INTERACTION_RANGE;
    pub const EXPLOSION_KNOCKBACK_RESISTANCE: &str = soulshale_data::names::attribute::GENERIC_EXPLOSION_KNOCKBACK_RESISTANCE;
    pub const FALL_DAMAGE_MULTIPLIER: &str = soulshale_data::names::attribute::GENERIC_FALL_DAMAGE_MULTIPLIER;
    pub const FLYING_SPEED: &str = soulshale_data::names::attribute::GENERIC_FLYING_SPEED;
    pub const FOLLOW_RANGE: &str = soulshale_data::names::attribute::GENERIC_FOLLOW_RANGE;
    pub const FRICTION_MODIFIER: &str = "minecraft:friction_modifier";
    pub const GRAVITY: &str = soulshale_data::names::attribute::GENERIC_GRAVITY;
    pub const JUMP_STRENGTH: &str = soulshale_data::names::attribute::GENERIC_JUMP_STRENGTH;
    pub const KNOCKBACK_RESISTANCE: &str = soulshale_data::names::attribute::GENERIC_KNOCKBACK_RESISTANCE;
    pub const MAX_HEALTH: &str = soulshale_data::names::attribute::GENERIC_MAX_HEALTH;
    pub const MINING_EFFICIENCY: &str = soulshale_data::names::attribute::PLAYER_MINING_EFFICIENCY;
    pub const MOVEMENT_EFFICIENCY: &str = soulshale_data::names::attribute::GENERIC_MOVEMENT_EFFICIENCY;
    pub const MOVEMENT_SPEED: &str = soulshale_data::names::attribute::GENERIC_MOVEMENT_SPEED;
    pub const OXYGEN_BONUS: &str = soulshale_data::names::attribute::GENERIC_OXYGEN_BONUS;
    pub const SAFE_FALL_DISTANCE: &str = soulshale_data::names::attribute::GENERIC_SAFE_FALL_DISTANCE;
    pub const SPAWN_REINFORCEMENTS: &str = soulshale_data::names::attribute::ZOMBIE_SPAWN_REINFORCEMENTS;
    pub const STEP_HEIGHT: &str = soulshale_data::names::attribute::GENERIC_STEP_HEIGHT;
    pub const SUBMERGED_MINING_SPEED: &str = soulshale_data::names::attribute::PLAYER_SUBMERGED_MINING_SPEED;
    pub const SWEEPING_DAMAGE_RATIO: &str = soulshale_data::names::attribute::PLAYER_SWEEPING_DAMAGE_RATIO;
    pub const TEMPT_RANGE: &str = "minecraft:tempt_range";
    pub const WATER_MOVEMENT_EFFICIENCY: &str = soulshale_data::names::attribute::GENERIC_WATER_MOVEMENT_EFFICIENCY;
    pub const WAYPOINT_TRANSMIT_RANGE: &str = "minecraft:waypoint_transmit_range";
}

pub mod particle_type {
    pub use soulshale_data::names::particle_type::*;
    pub const BLOCK_CRUMBLE: &str = "minecraft:block_crumble";
    pub const PAUSE_MOB_GROWTH: &str = "minecraft:pause_mob_growth";
    pub const RESET_MOB_GROWTH: &str = "minecraft:reset_mob_growth";
    pub const TRAIL: &str = "minecraft:trail";
}

pub mod loot_table {
    pub use soulshale_data::names::loot_table::*;
    pub const BRUSH_ARMADILLO: &str = "minecraft:brush_armadillo";
    pub const CARVE_PUMPKIN: &str = soulshale_data::names::loot_table::BLOCKS_CARVED_PUMPKIN;
    pub const CHARGED_CREEPER_ROOT: &str = "minecraft:charged_creeper_root";
    pub const GAMEPLAY_ARMADILLO_SHED: &str = "minecraft:gameplay_armadillo_shed";
    pub const GAMEPLAY_CHICKEN_LAY: &str = "minecraft:gameplay_chicken_lay";
    pub const GAMEPLAY_HERO_OF_THE_VILLAGE_BABY_GIFT: &str = "minecraft:gameplay_hero_of_the_village_baby_gift";
    pub const GAMEPLAY_HERO_OF_THE_VILLAGE_UNEMPLOYED_GIFT: &str = "minecraft:gameplay_hero_of_the_village_unemployed_gift";
    pub const HARVEST_BEEHIVE: &str = soulshale_data::names::loot_table::BLOCKS_BEEHIVE;
    pub const HARVEST_CAVE_VINE: &str = soulshale_data::names::loot_table::BLOCKS_CAVE_VINES;
    pub const HARVEST_SWEET_BERRY_BUSH: &str = soulshale_data::names::loot_table::BLOCKS_SWEET_BERRY_BUSH;
    pub const SHEARING_MOOSHROOM: &str = "minecraft:shearing_mooshroom";
    pub const SHEARING_SHEEP: &str = "minecraft:shearing_sheep";
    pub const SHEARING_SNOW_GOLEM: &str = "minecraft:shearing_snow_golem";
}

pub mod registry {
    pub use soulshale_data::names::registry::*;
    pub const ADVANCEMENT: &str = "minecraft:advancement";
    pub const CAT_SOUND_VARIANT: &str = "minecraft:cat_sound_variant";
    pub const CHICKEN_SOUND_VARIANT: &str = "minecraft:chicken_sound_variant";
    pub const CHICKEN_VARIANT: &str = "minecraft:chicken_variant";
    pub const COW_SOUND_VARIANT: &str = "minecraft:cow_sound_variant";
    pub const COW_VARIANT: &str = "minecraft:cow_variant";
    pub const LOOT_TABLE: &str = "minecraft:loot_table";
    pub const PIG_SOUND_VARIANT: &str = "minecraft:pig_sound_variant";
    pub const PIG_VARIANT: &str = "minecraft:pig_variant";
    pub const RECIPE: &str = "minecraft:recipe";
    pub const WOLF_SOUND_VARIANT: &str = "minecraft:wolf_sound_variant";
    pub const ZOMBIE_NAUTILUS_VARIANT: &str = "minecraft:zombie_nautilus_variant";
}

pub mod block {
    pub use soulshale_data::names::block::*;
    pub const BRITTLE_ICE: &str = "minecraft:brittle_ice";
    pub const COPPER_CHEST: &str = "minecraft:copper_chest";
    pub const DRIED_GHAST: &str = "minecraft:dried_ghast";
    pub const OXIDIZED_COPPER_GOLEM_STATUE: &str = "minecraft:oxidized_copper_golem_statue";
}

pub mod data_component_type {
    pub use soulshale_data::names::data_component_type::*;
    pub const ATTACK_RANGE: &str = "minecraft:attack_range";
    pub const AXOLOTL_VARIANT: &str = "minecraft:axolotl/variant";
    pub const CAT_COLLAR: &str = "minecraft:cat/collar";
    pub const CAT_SOUND_VARIANT: &str = "minecraft:cat/sound_variant";
    pub const CAT_VARIANT: &str = "minecraft:cat/variant";
    pub const CHICKEN_SOUND_VARIANT: &str = "minecraft:chicken/sound_variant";
    pub const CHICKEN_VARIANT: &str = "minecraft:chicken/variant";
    pub const COW_SOUND_VARIANT: &str = "minecraft:cow/sound_variant";
    pub const COW_VARIANT: &str = "minecraft:cow/variant";
    pub const DEATH_PROTECTION: &str = "minecraft:death_protection";
    pub const EQUIPPABLE: &str = "minecraft:equippable";
    pub const FOX_VARIANT: &str = "minecraft:fox/variant";
    pub const FROG_VARIANT: &str = "minecraft:frog/variant";
    pub const HORSE_VARIANT: &str = "minecraft:horse/variant";
    pub const ITEM_MODEL: &str = "minecraft:item_model";
    pub const KINETIC_WEAPON: &str = "minecraft:kinetic_weapon";
    pub const LLAMA_VARIANT: &str = "minecraft:llama/variant";
    pub const MINIMUM_ATTACK_CHARGE: &str = "minecraft:minimum_attack_charge";
    pub const MOOSHROOM_VARIANT: &str = "minecraft:mooshroom/variant";
    pub const PAINTING_VARIANT: &str = "minecraft:painting/variant";
    pub const PARROT_VARIANT: &str = "minecraft:parrot/variant";
    pub const PIERCING_WEAPON: &str = "minecraft:piercing_weapon";
    pub const PIG_SOUND_VARIANT: &str = "minecraft:pig/sound_variant";
    pub const PIG_VARIANT: &str = "minecraft:pig/variant";
    pub const RABBIT_VARIANT: &str = "minecraft:rabbit/variant";
    pub const SALMON_SIZE: &str = "minecraft:salmon/size";
    pub const SHEEP_COLOR: &str = "minecraft:sheep/color";
    pub const SHULKER_COLOR: &str = "minecraft:shulker/color";
    pub const SULFUR_CUBE_CONTENT: &str = "minecraft:sulfur_cube/content";
    pub const TOOLTIP_DISPLAY: &str = "minecraft:tooltip_display";
    pub const TROPICAL_FISH_BASE_COLOR: &str = "minecraft:tropical_fish/base_color";
    pub const TROPICAL_FISH_PATTERN: &str = "minecraft:tropical_fish/pattern";
    pub const TROPICAL_FISH_PATTERN_COLOR: &str = "minecraft:tropical_fish/pattern_color";
    pub const VILLAGER_VARIANT: &str = "minecraft:villager/variant";
    pub const WOLF_COLLAR: &str = "minecraft:wolf/collar";
    pub const WOLF_SOUND_VARIANT: &str = "minecraft:wolf/sound_variant";
    pub const WOLF_VARIANT: &str = "minecraft:wolf/variant";
    pub const ZOMBIE_NAUTILUS_VARIANT: &str = "minecraft:zombie_nautilus/variant";
}


pub mod context_int_provider {
    pub const BREWING_USES_DEFAULT: &str = "minecraft:brewing_uses_default";
}

pub mod menu {
    pub use soulshale_data::names::menu::*;
    pub const JUKEBOX: &str = "minecraft:jukebox";
}

pub mod recipe {
    pub const BLAST_FURNACE: &str = "minecraft:blast_furnace";
    pub const FURNACE: &str = "minecraft:furnace";
    pub const SMOKER: &str = "minecraft:smoker";
}

pub mod damage_type {
    pub use soulshale_data::names::damage_type::*;
    pub const ENDER_PEARL: &str = "minecraft:ender_pearl";
}

pub mod chicken_variant {
    pub const COLD: &str = "minecraft:cold";
    pub const TEMPERATE: &str = "minecraft:temperate";
    pub const WARM: &str = "minecraft:warm";
}

pub mod trade_set {
    pub const WANDERING_TRADER_BUYING: &str = "minecraft:wandering_trader_buying";
    pub const WANDERING_TRADER_COMMON: &str = "minecraft:wandering_trader_common";
    pub const WANDERING_TRADER_UNCOMMON: &str = "minecraft:wandering_trader_uncommon";
}

pub mod ticket_type {
    pub const FORCED: &str = "minecraft:forced";
    pub const PORTAL: &str = "minecraft:portal";
}

pub mod world_clock {
    pub const OVERWORLD: &str = "minecraft:overworld";
}

pub mod configured_feature {
    pub use soulshale_data::names::worldgen::configured_feature::*;
    pub const NYLIUM_BONEMEAL: &str = "minecraft:nylium_bonemeal";
    pub const ORANGE_POPLAR: &str = "minecraft:orange_poplar";
    pub const PALE_MOSS_PATCH_BONEMEAL: &str = "minecraft:pale_moss_patch_bonemeal";
    pub const PALE_OAK_BONEMEAL: &str = "minecraft:pale_oak_bonemeal";
    pub const RED_POPLAR: &str = "minecraft:red_poplar";
    pub const YELLOW_POPLAR: &str = "minecraft:yellow_poplar";
}

/// 1.21.1 tag handles; tags a newer version added are [`soulshale_data::tags::BlockTag::NONE`]
/// (or the matching `NONE`) and hold nothing.

/// 1.21.1 tag handles; tags a newer version added are [`soulshale_data::tags::BlockTag::NONE`]
/// (or the matching `NONE`) and hold nothing.
/// Block ids a newer version added: values no 1.21.1 block has.
pub mod block_ids {
    pub use soulshale_data::block::ids::*;
    use soulshale_data::block::BlockId;
    pub const BRITTLE_ICE: BlockId = BlockId(65535);
    pub const CACTUS_FLOWER: BlockId = BlockId(65534);
    pub const CLOSED_EYEBLOSSOM: BlockId = BlockId(65533);
    pub const COPPER_CHEST: BlockId = BlockId(65532);
    pub const COPPER_GOLEM_STATUE: BlockId = BlockId(65531);
    pub const CREAKING_HEART: BlockId = BlockId(65530);
    pub const DRIED_GHAST: BlockId = BlockId(65529);
    pub const ICICLE: BlockId = BlockId(65528);
    pub const OPEN_EYEBLOSSOM: BlockId = BlockId(65527);
    pub const PALE_MOSS_BLOCK: BlockId = BlockId(65526);
    pub const PALE_MOSS_CARPET: BlockId = BlockId(65525);
    pub const PALE_OAK_SAPLING: BlockId = BlockId(65524);
    pub const PALE_OAK_WOOD: BlockId = BlockId(65523);
    pub const POPLAR_SAPLING: BlockId = BlockId(65522);
    pub const POTENT_SULFUR: BlockId = BlockId(65521);
    pub const POTTED_CLOSED_EYEBLOSSOM: BlockId = BlockId(65520);
    pub const POTTED_OPEN_EYEBLOSSOM: BlockId = BlockId(65519);
    pub const RESIN_CLUMP: BlockId = BlockId(65518);
    pub const SHELF_MUSHROOM: BlockId = BlockId(65517);
    pub const SHORT_DRY_GRASS: BlockId = BlockId(65516);
    pub const STRAW_BED: BlockId = BlockId(65515);
    pub const SULFUR: BlockId = BlockId(65514);
    pub const SULFUR_SPIKE: BlockId = BlockId(65513);
    pub const TALL_DRY_GRASS: BlockId = BlockId(65512);
    pub const TEST_BLOCK: BlockId = BlockId(65511);
    pub const TEST_INSTANCE_BLOCK: BlockId = BlockId(65510);
    pub const WAXED_COPPER_CHEST: BlockId = BlockId(65509);
}

/// Entity type ids a newer version added: values no 1.21.1 entity has.
pub mod entity_ids {
    pub use soulshale_data::entity::ids::*;
    use soulshale_data::entity::EntityTypeId;
    pub const CAMEL_HUSK: EntityTypeId = EntityTypeId(30000);
    pub const COPPER_GOLEM: EntityTypeId = EntityTypeId(30001);
    pub const CREAKING: EntityTypeId = EntityTypeId(30002);
    pub const CUSHION: EntityTypeId = EntityTypeId(30003);
    pub const FROSTBITE: EntityTypeId = EntityTypeId(30004);
    pub const HAPPY_GHAST: EntityTypeId = EntityTypeId(30005);
    pub const ICE_BALL: EntityTypeId = EntityTypeId(30006);
    pub const LINGERING_POTION: EntityTypeId = EntityTypeId(30007);
    pub const MANNEQUIN: EntityTypeId = EntityTypeId(30008);
    pub const NAUTILUS: EntityTypeId = EntityTypeId(30009);
    pub const PARCHED: EntityTypeId = EntityTypeId(30010);
    pub const SPLASH_POTION: EntityTypeId = EntityTypeId(30011);
    pub const SULFUR_CUBE: EntityTypeId = EntityTypeId(30012);
    pub const ZOMBIE_NAUTILUS: EntityTypeId = EntityTypeId(30013);
}

/// Item ids a newer version added: values no 1.21.1 item has.
pub mod item_ids {
    pub use soulshale_data::item::ids::*;
    use soulshale_data::item::ItemId;
    pub const BLUE_EGG: ItemId = ItemId(30000);
    pub const BROWN_EGG: ItemId = ItemId(30001);
    pub const ICE_BALL: ItemId = ItemId(30002);
    pub const OPEN_EYEBLOSSOM: ItemId = ItemId(30003);
    pub const SULFUR_CUBE_BUCKET: ItemId = ItemId(30004);
}

pub mod tags {
    pub mod block {
        pub use soulshale_data::tags::block::*;
        pub const CONVERTIBLE_TO_MUD: soulshale_data::tags::BlockTag =
            soulshale_data::tags::block::CONVERTABLE_TO_MUD;
        pub const COPPER_CHESTS: soulshale_data::tags::BlockTag =
            soulshale_data::tags::BlockTag::NONE;
        pub const PALE_OAK_LOGS: soulshale_data::tags::BlockTag =
            soulshale_data::tags::BlockTag::NONE;
        pub const WOODEN_SHELVES: soulshale_data::tags::BlockTag =
            soulshale_data::tags::BlockTag::NONE;
        pub const BARS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CAMELS_SPAWNABLE_ON: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CANNOT_SUPPORT_KELP: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CANNOT_SUPPORT_SEAGRASS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CANNOT_SUPPORT_SNOW_LAYER: soulshale_data::tags::BlockTag = soulshale_data::tags::block::SNOW_LAYER_CANNOT_SURVIVE_ON;
        pub const CATS_CAN_LIE_ON: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CATS_CAN_SIT_ON: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CAT_DOES_NOT_TELEPORT_TO: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CAUSES_CONTINUOUS_GEYSER_ERUPTIONS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CAUSES_PERIODIC_GEYSER_ERUPTIONS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CAUSES_SUFFOCATION: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CONDUIT_EFFECT_BLOCK: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const COPPER: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const COPPER_GOLEM_STATUES: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const CUSHION_USES_COLLISION_SHAPE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const EDIBLE_FOR_SHEEP: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const ENABLES_BUBBLE_COLUMN_DRAG_DOWN: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const ENABLES_BUBBLE_COLUMN_PUSH_UP: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const ENDERMAN_DOES_NOT_TELEPORT_TO: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const ENTITIES_CAN_TELEPORT_TO: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const GROWS_CROPS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const HAPPY_GHAST_AVOIDS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const ICE_MELTS_WHEN_DESTROYED_ABOVE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const JUKEBOX_CONTAINERS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const LIGHTNING_RODS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const MELTS_ICICLE_ABOVE: soulshale_data::tags::BlockTag = soulshale_data::tags::block::ICE;
        pub const OVERRIDES_MUSHROOM_LIGHT_REQUIREMENT: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const PREVENTS_NEARBY_LEAF_DECAY: soulshale_data::tags::BlockTag = soulshale_data::tags::block::LOGS;
        pub const REQUIRED_FOR_POPLAR_LEAF_AMBIENCE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SCULK_GROWTH_INHIBITORS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SHEARS_EXTREME_BREAKING_SPEED: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SHEARS_MAJOR_BREAKING_SPEED: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SHEARS_MINOR_BREAKING_SPEED: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SPEEDS_UP_ZOMBIE_VILLAGER_CURING: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SPELEOTHEMS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_AZALEA: soulshale_data::tags::BlockTag = soulshale_data::tags::block::AZALEA_GROWS_ON;
        pub const SUPPORTS_BAMBOO: soulshale_data::tags::BlockTag = soulshale_data::tags::block::BAMBOO_PLANTABLE_ON;
        pub const SUPPORTS_BIG_DRIPLEAF: soulshale_data::tags::BlockTag = soulshale_data::tags::block::BIG_DRIPLEAF_PLACEABLE;
        pub const SUPPORTS_CACTUS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_CHORUS_FLOWER: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_CHORUS_PLANT: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_COCOA: soulshale_data::tags::BlockTag = soulshale_data::tags::block::JUNGLE_LOGS;
        pub const SUPPORTS_CRIMSON_FUNGUS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_CRIMSON_ROOTS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_CROPS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_DRY_VEGETATION: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_FROGSPAWN: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_HANGING_MANGROVE_PROPAGULE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_LILY_PAD: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_MANGROVE_PROPAGULE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_MELON_STEM: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_MELON_STEM_FRUIT: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_NETHER_SPROUTS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_NETHER_WART: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_PUMPKIN_STEM: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_PUMPKIN_STEM_FRUIT: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_SMALL_DRIPLEAF: soulshale_data::tags::BlockTag = soulshale_data::tags::block::SMALL_DRIPLEAF_PLACEABLE;
        pub const SUPPORTS_SUGAR_CANE: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_SUGAR_CANE_ADJACENTLY: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_VEGETATION: soulshale_data::tags::BlockTag = soulshale_data::tags::block::DIRT;
        pub const SUPPORTS_WARPED_FUNGUS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_WARPED_ROOTS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORTS_WITHER_ROSE: soulshale_data::tags::BlockTag = soulshale_data::tags::block::DIRT;
        pub const SUPPORT_OVERRIDE_CACTUS_FLOWER: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const SUPPORT_OVERRIDE_SNOW_LAYER: soulshale_data::tags::BlockTag = soulshale_data::tags::block::SNOW_LAYER_CAN_SURVIVE_ON;
        pub const TRIGGERS_AMBIENT_DRIED_GHAST_BLOCK_SOUNDS: soulshale_data::tags::BlockTag = soulshale_data::tags::BlockTag::NONE;
        pub const VILLAGERS_CAN_SLEEP_ON_BED: soulshale_data::tags::BlockTag = soulshale_data::tags::block::BEDS;
        pub const VILLAGER_BABIES_CAN_JUMP_ON_BED: soulshale_data::tags::BlockTag = soulshale_data::tags::block::BEDS;
    }
    pub mod item {
        pub use soulshale_data::tags::item::*;
        pub const BREWING_POTION_INPUTS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const CAMEL_HUSK_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const CAT_COLLAR_DYES: soulshale_data::tags::ItemTag = soulshale_data::tags::item::DYEABLE;
        pub const CAULDRON_CAN_REMOVE_DYE: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const DOUSES_CAMPFIRES: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const DROWNED_PREFERRED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const DUPLICATES_ALLAYS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const EGGS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const EXTENDABLE_MAPS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const FROSTBITE_PREFERRED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const FURNACE_MINECART_FUEL: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const GAZE_DISGUISE_EQUIPMENT: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const HAPPY_GHAST_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const HAPPY_GHAST_TEMPT_ITEMS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const LOOM_DYES: soulshale_data::tags::ItemTag = soulshale_data::tags::item::DYEABLE;
        pub const LOOM_PATTERNS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const MAP_INVISIBILITY_EQUIPMENT: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const NAUTILUS_BUCKET_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const NAUTILUS_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const NAUTILUS_TAMING_ITEMS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const PANDA_EATS_FROM_GROUND: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const PIGLIN_PREFERRED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const PIGLIN_SAFE_ARMOR: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const PILLAGER_PREFERRED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const SHEARABLE_FROM_COPPER_GOLEM: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const SKELETON_PREFERRED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const SPEARS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const SULFUR_CUBE_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const SULFUR_CUBE_SWALLOWABLE: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const VILLAGER_PICKS_UP: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const WITHER_SKELETON_DISLIKED_WEAPONS: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
        pub const WOLF_COLLAR_DYES: soulshale_data::tags::ItemTag = soulshale_data::tags::item::DYEABLE;
        pub const ZOMBIE_HORSE_FOOD: soulshale_data::tags::ItemTag = soulshale_data::tags::ItemTag::NONE;
    }
    pub mod entity_type {
        pub use soulshale_data::tags::entity_type::*;
        pub const BURN_IN_DAYLIGHT: soulshale_data::tags::EntityTypeTag =
            soulshale_data::tags::EntityTypeTag::NONE;
        pub const ACCEPTS_IRON_GOLEM_GIFT: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const CANDIDATE_FOR_IRON_GOLEM_GIFT: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const CANNOT_BE_AGE_LOCKED: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const CANNOT_BE_DISMOUNTED_BY_ITEM_USAGE: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const CANNOT_BE_PUSHED_ONTO_BOATS: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const CAN_FLOAT_WHILE_RIDDEN: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const DOES_NOT_BREAK_BRITTLE_ICE: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const FOLLOWABLE_FRIENDLY_MOBS: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const IMMUNE_TO_FREEZING: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::entity_type::FREEZE_IMMUNE_ENTITY_TYPES;
        pub const IMMUNE_TO_POISON: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::entity_type::IGNORES_POISON_AND_REGEN;
        pub const IMMUNE_TO_REGENERATION: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::entity_type::IGNORES_POISON_AND_REGEN;
        pub const IMMUNE_TO_WEAKNESS: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const IMMUNE_TO_WITHER: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const NAUTILUS_HOSTILES: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
        pub const NOT_AFFECTED_BY_GEYSERS: soulshale_data::tags::EntityTypeTag = soulshale_data::tags::EntityTypeTag::NONE;
    }
    pub mod biome {
        pub use soulshale_data::tags::biome::*;
        pub const SPAWNS_COLD_VARIANTS_UNDERGROUND: soulshale_data::tags::BiomeTag = soulshale_data::tags::BiomeTag::NONE;
    }
    pub mod tag_names {
        #[derive(Clone, Copy, Debug)]
        pub struct TagName(pub &'static str);
        impl TagName {
            pub const fn name(self) -> &'static str {
                self.0
            }
        }
    }

    pub mod potion {
        pub use super::tag_names::TagName;
        pub const HURTS_WATER_SENSITIVE_ENTITIES: TagName =
            TagName("minecraft:hurts_water_sensitive_entities");
        pub const EXTINGUISHES_ENTITIES: TagName = TagName("minecraft:extinguishes_entities");
        pub const REHYDRATES_AXOLOTLS: TagName = TagName("minecraft:rehydrates_axolotls");
        pub const DOUSES_FIRE: TagName = TagName("minecraft:douses_fire");
    }

    pub mod feature {
        pub use super::tag_names::TagName;
        pub const CAN_SPAWN_FROM_BONE_MEAL: TagName =
            TagName("minecraft:can_spawn_from_bone_meal");
    }

}

/// Block property values of newer releases (never present in 1.21.1 block states).
pub mod values {
    pub use soulshale_data::block::values::*;
    use soulshale_data::block::{PropertySlot, PropertyValue};

    macro_rules! fake_value {
        ($name:ident { $($variant:ident),* $(,)? }) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $name { $($variant),* }
            impl $name {
                pub const ALL: &[Self] = &[$(Self::$variant),*];
            }
            impl PropertyValue for $name {
                fn decode(_: &PropertySlot, _: u16) -> Self {
                    Self::ALL[0]
                }
                fn encode(self, _: &PropertySlot) -> Option<u16> {
                    None
                }
            }
        };
    }

    fake_value!(CreakingHeartState { Uprooted, Dormant, Awake });
    fake_value!(PotentSulfurState { Dry, Wet, Dormant, Erupting, Continuous });
    fake_value!(CopperGolemPose { Standing, Sitting, Running, Star });
    impl CopperGolemPose {
        pub const fn name(self) -> &'static str {
            match self {
                Self::Standing => "standing",
                Self::Sitting => "sitting",
                Self::Running => "running",
                Self::Star => "star",
            }
        }
    }
    fake_value!(SideChainPart { Unconnected, Right, Center, Left });
    fake_value!(TestBlockMode { Start, Log, Fail, Accept });
    impl TestBlockMode {
        pub const fn name(self) -> &'static str {
            match self {
                Self::Start => "start",
                Self::Log => "log",
                Self::Fail => "fail",
                Self::Accept => "accept",
            }
        }
    }
}

/// Block properties newer releases use and 1.21.1 blocks do not have. The handle `255` is
/// in no block, so reads return `None` and writes leave the state unchanged.
pub mod property {
    pub use soulshale_data::block::property::*;
    use soulshale_data::block::Property;

    use crate::compat::values::{
        CopperGolemPose, CreakingHeartState, PotentSulfurState, SideChainPart, TestBlockMode,
    };

    const FAKE: u8 = 255;
    pub const TIP: Property<bool> = Property::new(FAKE);
    pub const HYDRATION: Property<i32> = Property::new(FAKE);
    pub const PLAYLIST_MODE: Property<bool> = Property::new(FAKE);
    pub const CREAKING_HEART_STATE: Property<CreakingHeartState> = Property::new(FAKE);
    pub const NATURAL: Property<bool> = Property::new(FAKE);
    pub const POTENT_SULFUR_STATE: Property<PotentSulfurState> = Property::new(FAKE);
    pub const SEGMENT_AMOUNT: Property<i32> = Property::new(FAKE);
    pub const COPPER_GOLEM_POSE: Property<CopperGolemPose> = Property::new(FAKE);
    pub const SIDE_CHAIN: Property<SideChainPart> = Property::new(FAKE);
    pub const TEST_BLOCK_MODE: Property<TestBlockMode> = Property::new(FAKE);


}

