//! Built-in 1.21.1 brewing mixes (`BrewingRecipeRegistry`): 1.21.1 has no data-driven `brewing`
//! recipes, they are hardcoded. These are the fixed potion-to-potion mixes; container mixes
//! (gunpowder / dragon's breath) are not built here yet.

use soulshale_data::registry::{ITEM, POTION};
use soulshale_item::item::ItemStack;
use soulshale_protocol::components::ids;

use super::{Brewing, Ingredient, PotionMatch, potion_contents};

fn item_id(name: &str) -> u16 {
    ITEM.id(name)
        .unwrap_or_else(|| panic!("unknown item {name}"))
}

fn potion_id(name: &str) -> u16 {
    POTION
        .id(name)
        .unwrap_or_else(|| panic!("unknown potion {name}"))
}

fn single(item: u16) -> Ingredient {
    Ingredient {
        items: Box::new([item]),
        tag: None,
        listed: None,
        exact: None,
    }
}

fn mix(input: &str, reagent: &str, output: &str) -> Brewing {
    let potion_item = item_id("minecraft:potion");
    let output_stack = {
        let mut stack = ItemStack::new(potion_item, 1);
        stack
            .patch_mut()
            .set(ids::POTION_CONTENTS, potion_contents(potion_id(output)));
        stack
    };
    let short = |name: &str| name.rsplit(':').next().unwrap_or(name).to_owned();
    Brewing {
        id: format!(
            "minecraft:brewing/potion_{}_{}",
            short(input),
            short(reagent)
        ),
        input: single(potion_item),
        input_potion: PotionMatch::One(potion_id(input)),
        reagent: single(item_id(reagent)),
        reagent_potion: PotionMatch::Any,
        output: output_stack,
        preserve_potion: false,
    }
}

/// A 1.21.1 container mix (`PotionBrewing.addContainerRecipe`): the bottle item changes and the
/// potion of the input bottle is kept.
fn container(input_item: &str, reagent: &str, output_item: &str) -> Brewing {
    let short = |name: &str| name.rsplit(':').next().unwrap_or(name).to_owned();
    let output_stack = {
        let mut stack = ItemStack::new(item_id(output_item), 1);
        stack.patch_mut().set(
            ids::POTION_CONTENTS,
            potion_contents(potion_id("minecraft:water")),
        );
        stack
    };
    Brewing {
        id: format!(
            "minecraft:brewing/container_{}_{}",
            short(input_item),
            short(reagent)
        ),
        input: single(item_id(input_item)),
        input_potion: PotionMatch::Any,
        reagent: single(item_id(reagent)),
        reagent_potion: PotionMatch::Any,
        output: output_stack,
        preserve_potion: true,
    }
}

/// The fixed 1.21.1 brewing mixes in `BrewingRecipeRegistry.bootstrap` order.
pub(super) fn builtin() -> Vec<Brewing> {
    const MIXES: &[(&str, &str, &str)] = &[
        (
            "minecraft:water",
            "minecraft:nether_wart",
            "minecraft:awkward",
        ),
        ("minecraft:water", "minecraft:redstone", "minecraft:mundane"),
        (
            "minecraft:water",
            "minecraft:glowstone_dust",
            "minecraft:thick",
        ),
        (
            "minecraft:water",
            "minecraft:fermented_spider_eye",
            "minecraft:weakness",
        ),
        (
            "minecraft:awkward",
            "minecraft:golden_carrot",
            "minecraft:night_vision",
        ),
        (
            "minecraft:night_vision",
            "minecraft:redstone",
            "minecraft:long_night_vision",
        ),
        (
            "minecraft:night_vision",
            "minecraft:fermented_spider_eye",
            "minecraft:invisibility",
        ),
        (
            "minecraft:long_night_vision",
            "minecraft:fermented_spider_eye",
            "minecraft:long_invisibility",
        ),
        (
            "minecraft:invisibility",
            "minecraft:redstone",
            "minecraft:long_invisibility",
        ),
        (
            "minecraft:awkward",
            "minecraft:rabbit_foot",
            "minecraft:leaping",
        ),
        (
            "minecraft:leaping",
            "minecraft:redstone",
            "minecraft:long_leaping",
        ),
        (
            "minecraft:leaping",
            "minecraft:glowstone_dust",
            "minecraft:strong_leaping",
        ),
        (
            "minecraft:leaping",
            "minecraft:fermented_spider_eye",
            "minecraft:slowness",
        ),
        (
            "minecraft:long_leaping",
            "minecraft:fermented_spider_eye",
            "minecraft:long_slowness",
        ),
        (
            "minecraft:slowness",
            "minecraft:redstone",
            "minecraft:long_slowness",
        ),
        (
            "minecraft:slowness",
            "minecraft:glowstone_dust",
            "minecraft:strong_slowness",
        ),
        (
            "minecraft:awkward",
            "minecraft:magma_cream",
            "minecraft:fire_resistance",
        ),
        (
            "minecraft:fire_resistance",
            "minecraft:redstone",
            "minecraft:long_fire_resistance",
        ),
        (
            "minecraft:awkward",
            "minecraft:sugar",
            "minecraft:swiftness",
        ),
        (
            "minecraft:swiftness",
            "minecraft:redstone",
            "minecraft:long_swiftness",
        ),
        (
            "minecraft:swiftness",
            "minecraft:glowstone_dust",
            "minecraft:strong_swiftness",
        ),
        (
            "minecraft:swiftness",
            "minecraft:fermented_spider_eye",
            "minecraft:slowness",
        ),
        (
            "minecraft:long_swiftness",
            "minecraft:fermented_spider_eye",
            "minecraft:long_slowness",
        ),
        (
            "minecraft:awkward",
            "minecraft:spider_eye",
            "minecraft:poison",
        ),
        (
            "minecraft:poison",
            "minecraft:redstone",
            "minecraft:long_poison",
        ),
        (
            "minecraft:poison",
            "minecraft:glowstone_dust",
            "minecraft:strong_poison",
        ),
        (
            "minecraft:poison",
            "minecraft:fermented_spider_eye",
            "minecraft:harming",
        ),
        (
            "minecraft:long_poison",
            "minecraft:fermented_spider_eye",
            "minecraft:harming",
        ),
        (
            "minecraft:strong_poison",
            "minecraft:fermented_spider_eye",
            "minecraft:strong_harming",
        ),
        (
            "minecraft:awkward",
            "minecraft:ghast_tear",
            "minecraft:regeneration",
        ),
        (
            "minecraft:regeneration",
            "minecraft:redstone",
            "minecraft:long_regeneration",
        ),
        (
            "minecraft:regeneration",
            "minecraft:glowstone_dust",
            "minecraft:strong_regeneration",
        ),
        (
            "minecraft:awkward",
            "minecraft:blaze_powder",
            "minecraft:strength",
        ),
        (
            "minecraft:strength",
            "minecraft:redstone",
            "minecraft:long_strength",
        ),
        (
            "minecraft:strength",
            "minecraft:glowstone_dust",
            "minecraft:strong_strength",
        ),
        (
            "minecraft:awkward",
            "minecraft:glistering_melon_slice",
            "minecraft:healing",
        ),
        (
            "minecraft:healing",
            "minecraft:glowstone_dust",
            "minecraft:strong_healing",
        ),
        (
            "minecraft:healing",
            "minecraft:fermented_spider_eye",
            "minecraft:harming",
        ),
        (
            "minecraft:strong_healing",
            "minecraft:fermented_spider_eye",
            "minecraft:strong_harming",
        ),
        (
            "minecraft:harming",
            "minecraft:glowstone_dust",
            "minecraft:strong_harming",
        ),
        (
            "minecraft:awkward",
            "minecraft:turtle_helmet",
            "minecraft:turtle_master",
        ),
        (
            "minecraft:turtle_master",
            "minecraft:redstone",
            "minecraft:long_turtle_master",
        ),
        (
            "minecraft:turtle_master",
            "minecraft:glowstone_dust",
            "minecraft:strong_turtle_master",
        ),
        (
            "minecraft:awkward",
            "minecraft:phantom_membrane",
            "minecraft:slow_falling",
        ),
        (
            "minecraft:slow_falling",
            "minecraft:redstone",
            "minecraft:long_slow_falling",
        ),
        (
            "minecraft:awkward",
            "minecraft:pufferfish",
            "minecraft:water_breathing",
        ),
        (
            "minecraft:water_breathing",
            "minecraft:redstone",
            "minecraft:long_water_breathing",
        ),
        (
            "minecraft:awkward",
            "minecraft:wind_charge",
            "minecraft:wind_charged",
        ),
        (
            "minecraft:awkward",
            "minecraft:slime_block",
            "minecraft:oozing",
        ),
        ("minecraft:awkward", "minecraft:stone", "minecraft:infested"),
        ("minecraft:awkward", "minecraft:cobweb", "minecraft:weaving"),
    ];
    let mut recipes: Vec<Brewing> = MIXES
        .iter()
        .map(|(input, reagent, output)| mix(input, reagent, output))
        .collect();
    // `PotionBrewing.addContainerRecipe` of 1.21.1.
    recipes.push(container(
        "minecraft:potion",
        "minecraft:gunpowder",
        "minecraft:splash_potion",
    ));
    recipes.push(container(
        "minecraft:splash_potion",
        "minecraft:dragon_breath",
        "minecraft:lingering_potion",
    ));
    recipes
}
