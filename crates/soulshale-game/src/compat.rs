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
