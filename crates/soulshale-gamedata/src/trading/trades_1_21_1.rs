//! Minecraft 1.21.1 built-in villager and wandering trader offers.
//!
//! 1.21.1 has no `minecraft:villager_trade` or `minecraft:trade_set` registries: the offers
//! live in `VillagerTrades`. This module rebuilds the same tables as [`TradeData`] so the
//! data-pack trade path drives them, including the 1.21.1 random-sequence sets.

use std::collections::HashMap;

use serde_json::json;
use soulshale_data::registry::ITEM;
use soulshale_item::item::ItemStack;

use super::data::{TradeCost, TradeData, TradeSet, VillagerTrade};
use crate::loot::{LootCondition, LootFloat, LootFunction, LootInt};

fn item(name: &str) -> u16 {
    ITEM.id(name)
        .unwrap_or_else(|| panic!("built-in 1.21.1 trade item {name} is missing"))
}

fn cost(name: &str, count: i32) -> TradeCost {
    TradeCost {
        item: item(name),
        count: LootInt::constant(count),
        components: Vec::new(),
    }
}

fn offer(
    wants: TradeCost,
    additional_wants: Option<TradeCost>,
    gives: ItemStack,
    max_uses: i32,
    xp: i32,
    reputation_discount: f32,
) -> VillagerTrade {
    VillagerTrade {
        wants,
        additional_wants,
        gives,
        max_uses: LootInt::constant(max_uses),
        xp: LootInt::constant(xp),
        reputation_discount: LootFloat::constant(reputation_discount),
        merchant_predicate: None,
        given_item_modifier: None,
        double_trade_price_enchantments: None,
    }
}

/// Parses one of the built-in loot modifiers; an unavailable modifier leaves the offer plain.
fn modifier(v: serde_json::Value) -> Option<LootFunction> {
    LootFunction::parse(&v, "built-in 1.21.1 villager trade").ok()
}

fn items_for_emeralds(
    item_name: &str,
    count: i32,
    emerald_cost: i32,
    max_uses: i32,
    xp: i32,
    price: f32,
) -> VillagerTrade {
    offer(
        cost("minecraft:emerald", emerald_cost),
        None,
        ItemStack::new(item(item_name), count),
        max_uses,
        xp,
        price,
    )
}

fn emerald_for_items(
    item_name: &str,
    count: i32,
    emerald_amount: i32,
    max_uses: i32,
    xp: i32,
    price: f32,
) -> VillagerTrade {
    offer(
        cost(item_name, count),
        None,
        ItemStack::new(item("minecraft:emerald"), emerald_amount),
        max_uses,
        xp,
        price,
    )
}

fn enchanted_item_for_emeralds(
    item_name: &str,
    base_cost: i32,
    max_uses: i32,
    xp: i32,
    price: f32,
) -> VillagerTrade {
    let mut t = offer(
        cost("minecraft:emerald", base_cost),
        None,
        ItemStack::new(item(item_name), 1),
        max_uses,
        xp,
        price,
    );
    t.given_item_modifier = modifier(json!({
        "function": "minecraft:enchant_randomly",
        "only_compatible": true,
        "include_additional_cost_component": true
    }));
    t
}

fn enchant_book_for_emeralds(xp: i32) -> VillagerTrade {
    let mut t = offer(
        cost("minecraft:emerald", 2),
        None,
        ItemStack::new(item("minecraft:book"), 1),
        12,
        xp,
        0.05,
    );
    t.given_item_modifier = modifier(json!({
        "function": "minecraft:enchant_randomly",
        "options": ["#minecraft:tradeable"],
        "only_compatible": false,
        "include_additional_cost_component": true
    }));
    t
}

fn suspicious_stew_for_emerald(effects: &[(&str, i32)], xp: i32, price: f32) -> VillagerTrade {
    let mut t = offer(
        cost("minecraft:emerald", 1),
        None,
        ItemStack::new(item("minecraft:suspicious_stew"), 1),
        12,
        xp,
        price,
    );
    let effects: Vec<_> = effects
        .iter()
        .map(|(effect, duration)| json!({"type": effect, "duration": duration}))
        .collect();
    t.given_item_modifier =
        modifier(json!({"function": "minecraft:set_stew_effect", "effects": effects}));
    t
}

fn dyed_armor_for_emeralds(
    item_name: &str,
    emerald_cost: i32,
    max_uses: i32,
    xp: i32,
) -> VillagerTrade {
    let mut t = offer(
        cost("minecraft:emerald", emerald_cost),
        None,
        ItemStack::new(item(item_name), 1),
        max_uses,
        xp,
        0.2,
    );
    t.given_item_modifier =
        modifier(json!({"function": "minecraft:set_random_dyes", "number_of_dyes": 1}));
    t
}

fn items_and_emeralds_to_items(
    from: &str,
    from_count: i32,
    emerald_cost: i32,
    to: &str,
    to_count: i32,
    max_uses: i32,
    xp: i32,
    price: f32,
) -> VillagerTrade {
    offer(
        cost(from, from_count),
        Some(cost("minecraft:emerald", emerald_cost)),
        ItemStack::new(item(to), to_count),
        max_uses,
        xp,
        price,
    )
}

fn tipped_arrow_for_items_and_emeralds(
    from: &str,
    from_count: i32,
    emerald_cost: i32,
    to_count: i32,
    max_uses: i32,
    xp: i32,
    price: f32,
) -> VillagerTrade {
    let mut t = offer(
        cost("minecraft:emerald", emerald_cost),
        Some(cost(from, from_count)),
        ItemStack::new(item("minecraft:tipped_arrow"), to_count),
        max_uses,
        xp,
        price,
    );
    t.given_item_modifier = modifier(json!({"function": "minecraft:set_random_potion"}));
    t
}

fn treasure_map_for_emeralds(
    emerald_cost: i32,
    destination: &str,
    display_name: &str,
    max_uses: i32,
    xp: i32,
) -> VillagerTrade {
    let decoration = match destination {
        "minecraft:on_ocean_explorer_maps" => "minecraft:monument",
        "minecraft:on_trial_chambers_maps" => "minecraft:trial_chambers",
        _ => "minecraft:mansion",
    };
    let mut t = offer(
        cost("minecraft:emerald", emerald_cost),
        Some(cost("minecraft:compass", 1)),
        ItemStack::new(item("minecraft:filled_map"), 1),
        max_uses,
        xp,
        0.2,
    );
    t.given_item_modifier = modifier(json!({
        "function": "minecraft:exploration_map",
        "destination": format!("#{destination}"),
        "decoration": decoration,
        "zoom": 2,
        "search_radius": 100,
        "skip_existing_chunks": true
    }));
    let _ = display_name;
    t
}

fn emeralds_for_villager_type(
    emerald_cost: i32,
    max_uses: i32,
    xp: i32,
    variants: &[(&str, &str)],
) -> Vec<VillagerTrade> {
    variants
        .iter()
        .map(|(villager_type, boat)| {
            let mut t = offer(
                cost("minecraft:emerald", emerald_cost),
                None,
                ItemStack::new(item(boat), 1),
                max_uses,
                xp,
                0.05,
            );
            t.merchant_predicate = LootCondition::parse(
                &json!({
                    "condition": "minecraft:entity_properties",
                    "entity": "this",
                    "predicate": {"predicates": {"minecraft:villager/variant": villager_type}}
                }),
                "built-in 1.21.1 boat trade",
            )
            .ok();
            t
        })
        .collect()
}

/// One built-in listing; complex offers expand to several predicate-guarded entries.
#[derive(Clone, Copy)]
enum Listing {
    Items(&'static str, i32, i32, i32, i32, f32),
    Buy(&'static str, i32, i32, i32, i32, f32),
    EnchantedItem(&'static str, i32, i32, i32, f32),
    EnchantBook(i32),
    Stew(&'static [(&'static str, i32)], i32, f32),
    DyedArmor(&'static str, i32, i32, i32),
    Convert(&'static str, i32, i32, &'static str, i32, i32, i32, f32),
    TippedArrow(&'static str, i32, i32, i32, i32, i32, f32),
    Map(i32, &'static str, &'static str, i32, i32),
    Boat(i32, i32, i32, &'static [(&'static str, &'static str)]),
}

fn build(l: Listing) -> Vec<VillagerTrade> {
    match l {
        Listing::Items(i, n, e, u, x, p) => vec![items_for_emeralds(i, n, e, u, x, p)],
        Listing::Buy(i, n, e, u, x, p) => vec![emerald_for_items(i, n, e, u, x, p)],
        Listing::EnchantedItem(i, c, u, x, p) => vec![enchanted_item_for_emeralds(i, c, u, x, p)],
        Listing::EnchantBook(x) => vec![enchant_book_for_emeralds(x)],
        Listing::Stew(e, x, p) => vec![suspicious_stew_for_emerald(e, x, p)],
        Listing::DyedArmor(i, c, u, x) => vec![dyed_armor_for_emeralds(i, c, u, x)],
        Listing::Convert(f, fc, e, t, tc, u, x, p) => {
            vec![items_and_emeralds_to_items(f, fc, e, t, tc, u, x, p)]
        }
        Listing::TippedArrow(f, fc, e, tc, u, x, p) => {
            vec![tipped_arrow_for_items_and_emeralds(f, fc, e, tc, u, x, p)]
        }
        Listing::Map(e, d, n, u, x) => vec![treasure_map_for_emeralds(e, d, n, u, x)],
        Listing::Boat(c, u, x, m) => emeralds_for_villager_type(c, u, x, m),
    }
}

const PROFESSIONS: &[(&str, &[&[Listing]])] = &[
    (
        "minecraft:armorer",
        &[
            &[
                Listing::Buy("minecraft:coal", 15, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:iron_leggings", 1, 7, 12, 1, 0.200000),
                Listing::Items("minecraft:iron_boots", 1, 4, 12, 1, 0.200000),
                Listing::Items("minecraft:iron_helmet", 1, 5, 12, 1, 0.200000),
                Listing::Items("minecraft:iron_chestplate", 1, 9, 12, 1, 0.200000),
            ],
            &[
                Listing::Buy("minecraft:iron_ingot", 4, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:bell", 1, 36, 12, 5, 0.200000),
                Listing::Items("minecraft:chainmail_boots", 1, 1, 12, 5, 0.200000),
                Listing::Items("minecraft:chainmail_leggings", 1, 3, 12, 5, 0.200000),
            ],
            &[
                Listing::Buy("minecraft:lava_bucket", 1, 1, 12, 20, 0.050000),
                Listing::Buy("minecraft:diamond", 1, 1, 12, 20, 0.050000),
                Listing::Items("minecraft:chainmail_helmet", 1, 1, 12, 10, 0.200000),
                Listing::Items("minecraft:chainmail_chestplate", 1, 4, 12, 10, 0.200000),
                Listing::Items("minecraft:shield", 1, 5, 12, 10, 0.200000),
            ],
            &[
                Listing::EnchantedItem("minecraft:diamond_leggings", 14, 3, 15, 0.200000),
                Listing::EnchantedItem("minecraft:diamond_boots", 8, 3, 15, 0.200000),
            ],
            &[
                Listing::EnchantedItem("minecraft:diamond_helmet", 8, 3, 30, 0.200000),
                Listing::EnchantedItem("minecraft:diamond_chestplate", 16, 3, 30, 0.200000),
            ],
        ],
    ),
    (
        "minecraft:butcher",
        &[
            &[
                Listing::Buy("minecraft:chicken", 14, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:porkchop", 7, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:rabbit", 4, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:rabbit_stew", 1, 1, 12, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:coal", 15, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:cooked_porkchop", 5, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:cooked_chicken", 8, 1, 16, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:mutton", 7, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:beef", 10, 1, 16, 20, 0.050000),
            ],
            &[Listing::Buy(
                "minecraft:dried_kelp_block",
                10,
                1,
                12,
                30,
                0.050000,
            )],
            &[Listing::Buy(
                "minecraft:sweet_berries",
                10,
                1,
                12,
                30,
                0.050000,
            )],
        ],
    ),
    (
        "minecraft:cartographer",
        &[
            &[
                Listing::Buy("minecraft:paper", 24, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:map", 1, 7, 12, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:glass_pane", 11, 1, 16, 10, 0.050000),
                Listing::Map(
                    13,
                    "minecraft:on_ocean_explorer_maps",
                    "filled_map.monument",
                    12,
                    5,
                ),
            ],
            &[
                Listing::Buy("minecraft:compass", 1, 1, 12, 20, 0.050000),
                Listing::Map(
                    14,
                    "minecraft:on_woodland_explorer_maps",
                    "filled_map.mansion",
                    12,
                    10,
                ),
                Listing::Map(
                    12,
                    "minecraft:on_trial_chambers_maps",
                    "filled_map.trial_chambers",
                    12,
                    10,
                ),
            ],
            &[
                Listing::Items("minecraft:item_frame", 1, 7, 12, 15, 0.050000),
                Listing::Items("minecraft:white_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:blue_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:light_blue_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:red_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:pink_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:green_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:lime_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:gray_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:black_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:purple_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:magenta_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:cyan_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:brown_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:yellow_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:orange_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:light_gray_banner", 1, 3, 12, 15, 0.050000),
            ],
            &[Listing::Items(
                "minecraft:globe_banner_pattern",
                1,
                8,
                12,
                30,
                0.050000,
            )],
        ],
    ),
    (
        "minecraft:cleric",
        &[
            &[
                Listing::Buy("minecraft:rotten_flesh", 32, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:redstone", 2, 1, 12, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:gold_ingot", 3, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:lapis_lazuli", 1, 1, 12, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:rabbit_foot", 2, 1, 12, 20, 0.050000),
                Listing::Items("minecraft:glowstone", 1, 4, 12, 10, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:turtle_scute", 4, 1, 12, 30, 0.050000),
                Listing::Buy("minecraft:glass_bottle", 9, 1, 12, 30, 0.050000),
                Listing::Items("minecraft:ender_pearl", 1, 5, 12, 15, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:nether_wart", 22, 1, 12, 30, 0.050000),
                Listing::Items("minecraft:experience_bottle", 1, 3, 12, 30, 0.050000),
            ],
        ],
    ),
    (
        "minecraft:farmer",
        &[
            &[
                Listing::Buy("minecraft:wheat", 20, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:potato", 26, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:carrot", 22, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:beetroot", 15, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:bread", 6, 1, 16, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:pumpkin", 6, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:pumpkin_pie", 4, 1, 12, 5, 0.050000),
                Listing::Items("minecraft:apple", 4, 1, 16, 5, 0.050000),
            ],
            &[
                Listing::Items("minecraft:cookie", 18, 3, 12, 10, 0.050000),
                Listing::Buy("minecraft:melon", 4, 1, 12, 20, 0.050000),
            ],
            &[
                Listing::Items("minecraft:cake", 1, 1, 12, 15, 0.050000),
                Listing::Stew(&[("minecraft:night_vision", 100)], 15, 0.050000),
                Listing::Stew(&[("minecraft:jump_boost", 160)], 15, 0.050000),
                Listing::Stew(&[("minecraft:weakness", 140)], 15, 0.050000),
                Listing::Stew(&[("minecraft:blindness", 120)], 15, 0.050000),
                Listing::Stew(&[("minecraft:poison", 280)], 15, 0.050000),
                Listing::Stew(&[("minecraft:saturation", 7)], 15, 0.050000),
            ],
            &[
                Listing::Items("minecraft:golden_carrot", 3, 3, 12, 30, 0.050000),
                Listing::Items("minecraft:glistering_melon_slice", 3, 4, 12, 30, 0.050000),
            ],
        ],
    ),
    (
        "minecraft:fisherman",
        &[
            &[
                Listing::Buy("minecraft:string", 20, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:coal", 10, 1, 16, 2, 0.050000),
                Listing::Convert(
                    "minecraft:cod",
                    6,
                    1,
                    "minecraft:cooked_cod",
                    6,
                    16,
                    1,
                    0.050000,
                ),
                Listing::Items("minecraft:cod_bucket", 1, 3, 16, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:cod", 15, 1, 16, 10, 0.050000),
                Listing::Convert(
                    "minecraft:salmon",
                    6,
                    1,
                    "minecraft:cooked_salmon",
                    6,
                    16,
                    5,
                    0.050000,
                ),
                Listing::Items("minecraft:campfire", 1, 2, 12, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:salmon", 13, 1, 16, 20, 0.050000),
                Listing::EnchantedItem("minecraft:fishing_rod", 3, 3, 10, 0.200000),
            ],
            &[Listing::Buy(
                "minecraft:tropical_fish",
                6,
                1,
                12,
                30,
                0.050000,
            )],
            &[
                Listing::Buy("minecraft:pufferfish", 4, 1, 12, 30, 0.050000),
                Listing::Boat(
                    1,
                    12,
                    30,
                    &[
                        ("minecraft:plains", "minecraft:oak_boat"),
                        ("minecraft:taiga", "minecraft:spruce_boat"),
                        ("minecraft:snow", "minecraft:spruce_boat"),
                        ("minecraft:desert", "minecraft:jungle_boat"),
                        ("minecraft:jungle", "minecraft:jungle_boat"),
                        ("minecraft:savanna", "minecraft:acacia_boat"),
                        ("minecraft:swamp", "minecraft:dark_oak_boat"),
                    ],
                ),
            ],
        ],
    ),
    (
        "minecraft:fletcher",
        &[
            &[
                Listing::Buy("minecraft:stick", 32, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:arrow", 16, 1, 12, 1, 0.050000),
                Listing::Convert(
                    "minecraft:gravel",
                    10,
                    1,
                    "minecraft:flint",
                    10,
                    12,
                    1,
                    0.050000,
                ),
            ],
            &[
                Listing::Buy("minecraft:flint", 26, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:bow", 1, 2, 12, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:string", 14, 1, 16, 20, 0.050000),
                Listing::Items("minecraft:crossbow", 1, 3, 12, 10, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:feather", 24, 1, 16, 30, 0.050000),
                Listing::EnchantedItem("minecraft:bow", 2, 3, 15, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:tripwire_hook", 8, 1, 12, 30, 0.050000),
                Listing::EnchantedItem("minecraft:crossbow", 3, 3, 15, 0.050000),
                Listing::TippedArrow("minecraft:arrow", 5, 2, 5, 12, 30, 0.050000),
            ],
        ],
    ),
    (
        "minecraft:leatherworker",
        &[
            &[
                Listing::Buy("minecraft:leather", 6, 1, 16, 2, 0.050000),
                Listing::DyedArmor("minecraft:leather_leggings", 3, 12, 1),
                Listing::DyedArmor("minecraft:leather_chestplate", 7, 12, 1),
            ],
            &[
                Listing::Buy("minecraft:flint", 26, 1, 12, 10, 0.050000),
                Listing::DyedArmor("minecraft:leather_helmet", 5, 12, 5),
                Listing::DyedArmor("minecraft:leather_boots", 4, 12, 5),
            ],
            &[
                Listing::Buy("minecraft:rabbit_hide", 9, 1, 12, 20, 0.050000),
                Listing::DyedArmor("minecraft:leather_chestplate", 7, 12, 1),
            ],
            &[
                Listing::Buy("minecraft:turtle_scute", 4, 1, 12, 30, 0.050000),
                Listing::DyedArmor("minecraft:leather_horse_armor", 6, 12, 15),
            ],
            &[
                Listing::Items("minecraft:saddle", 1, 6, 12, 30, 0.200000),
                Listing::DyedArmor("minecraft:leather_helmet", 5, 12, 30),
            ],
        ],
    ),
    (
        "minecraft:librarian",
        &[
            &[
                Listing::Buy("minecraft:paper", 24, 1, 16, 2, 0.050000),
                Listing::EnchantBook(1),
                Listing::Items("minecraft:bookshelf", 1, 9, 12, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:book", 4, 1, 12, 10, 0.050000),
                Listing::EnchantBook(5),
                Listing::Items("minecraft:lantern", 1, 1, 12, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:ink_sac", 5, 1, 12, 20, 0.050000),
                Listing::EnchantBook(10),
                Listing::Items("minecraft:glass", 4, 1, 12, 10, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:writable_book", 2, 1, 12, 30, 0.050000),
                Listing::EnchantBook(15),
                Listing::Items("minecraft:clock", 1, 5, 12, 15, 0.050000),
                Listing::Items("minecraft:compass", 1, 4, 12, 15, 0.050000),
            ],
            &[Listing::Items(
                "minecraft:name_tag",
                1,
                20,
                12,
                30,
                0.050000,
            )],
        ],
    ),
    (
        "minecraft:mason",
        &[
            &[
                Listing::Buy("minecraft:clay_ball", 10, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:brick", 10, 1, 16, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:stone", 20, 1, 16, 10, 0.050000),
                Listing::Items("minecraft:chiseled_stone_bricks", 4, 1, 16, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:granite", 16, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:andesite", 16, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:diorite", 16, 1, 16, 20, 0.050000),
                Listing::Items("minecraft:dripstone_block", 4, 1, 16, 10, 0.050000),
                Listing::Items("minecraft:polished_andesite", 4, 1, 16, 10, 0.050000),
                Listing::Items("minecraft:polished_diorite", 4, 1, 16, 10, 0.050000),
                Listing::Items("minecraft:polished_granite", 4, 1, 16, 10, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:quartz", 12, 1, 12, 30, 0.050000),
                Listing::Items("minecraft:orange_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:white_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:blue_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:light_blue_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:gray_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:light_gray_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:black_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:red_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:pink_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:magenta_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:lime_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:green_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:cyan_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:purple_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:yellow_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:brown_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:orange_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:white_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:blue_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items(
                    "minecraft:light_blue_glazed_terracotta",
                    1,
                    1,
                    12,
                    15,
                    0.050000,
                ),
                Listing::Items("minecraft:gray_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items(
                    "minecraft:light_gray_glazed_terracotta",
                    1,
                    1,
                    12,
                    15,
                    0.050000,
                ),
                Listing::Items("minecraft:black_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:red_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:pink_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items(
                    "minecraft:magenta_glazed_terracotta",
                    1,
                    1,
                    12,
                    15,
                    0.050000,
                ),
                Listing::Items("minecraft:lime_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:green_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:cyan_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:purple_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:yellow_glazed_terracotta", 1, 1, 12, 15, 0.050000),
                Listing::Items("minecraft:brown_glazed_terracotta", 1, 1, 12, 15, 0.050000),
            ],
            &[
                Listing::Items("minecraft:quartz_pillar", 1, 1, 12, 30, 0.050000),
                Listing::Items("minecraft:quartz_block", 1, 1, 12, 30, 0.050000),
            ],
        ],
    ),
    (
        "minecraft:shepherd",
        &[
            &[
                Listing::Buy("minecraft:white_wool", 18, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:brown_wool", 18, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:black_wool", 18, 1, 16, 2, 0.050000),
                Listing::Buy("minecraft:gray_wool", 18, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:shears", 1, 2, 12, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:white_dye", 12, 1, 16, 10, 0.050000),
                Listing::Buy("minecraft:gray_dye", 12, 1, 16, 10, 0.050000),
                Listing::Buy("minecraft:black_dye", 12, 1, 16, 10, 0.050000),
                Listing::Buy("minecraft:light_blue_dye", 12, 1, 16, 10, 0.050000),
                Listing::Buy("minecraft:lime_dye", 12, 1, 16, 10, 0.050000),
                Listing::Items("minecraft:white_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:orange_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:magenta_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:light_blue_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:yellow_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:lime_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:pink_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:gray_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:light_gray_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:cyan_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:purple_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:blue_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:brown_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:green_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:red_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:black_wool", 1, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:white_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:orange_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:magenta_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:light_blue_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:yellow_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:lime_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:pink_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:gray_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:light_gray_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:cyan_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:purple_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:blue_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:brown_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:green_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:red_carpet", 4, 1, 16, 5, 0.050000),
                Listing::Items("minecraft:black_carpet", 4, 1, 16, 5, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:yellow_dye", 12, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:light_gray_dye", 12, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:orange_dye", 12, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:red_dye", 12, 1, 16, 20, 0.050000),
                Listing::Buy("minecraft:pink_dye", 12, 1, 16, 20, 0.050000),
                Listing::Items("minecraft:white_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:yellow_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:red_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:black_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:blue_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:brown_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:cyan_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:gray_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:green_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:light_blue_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:light_gray_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:lime_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:magenta_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:orange_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:pink_bed", 1, 3, 12, 10, 0.050000),
                Listing::Items("minecraft:purple_bed", 1, 3, 12, 10, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:brown_dye", 12, 1, 16, 30, 0.050000),
                Listing::Buy("minecraft:purple_dye", 12, 1, 16, 30, 0.050000),
                Listing::Buy("minecraft:blue_dye", 12, 1, 16, 30, 0.050000),
                Listing::Buy("minecraft:green_dye", 12, 1, 16, 30, 0.050000),
                Listing::Buy("minecraft:magenta_dye", 12, 1, 16, 30, 0.050000),
                Listing::Buy("minecraft:cyan_dye", 12, 1, 16, 30, 0.050000),
                Listing::Items("minecraft:white_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:blue_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:light_blue_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:red_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:pink_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:green_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:lime_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:gray_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:black_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:purple_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:magenta_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:cyan_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:brown_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:yellow_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:orange_banner", 1, 3, 12, 15, 0.050000),
                Listing::Items("minecraft:light_gray_banner", 1, 3, 12, 15, 0.050000),
            ],
            &[Listing::Items("minecraft:painting", 3, 2, 12, 30, 0.050000)],
        ],
    ),
    (
        "minecraft:toolsmith",
        &[
            &[
                Listing::Buy("minecraft:coal", 15, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:stone_axe", 1, 1, 12, 1, 0.200000),
                Listing::Items("minecraft:stone_shovel", 1, 1, 12, 1, 0.200000),
                Listing::Items("minecraft:stone_pickaxe", 1, 1, 12, 1, 0.200000),
                Listing::Items("minecraft:stone_hoe", 1, 1, 12, 1, 0.200000),
            ],
            &[
                Listing::Buy("minecraft:iron_ingot", 4, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:bell", 1, 36, 12, 5, 0.200000),
            ],
            &[
                Listing::Buy("minecraft:flint", 30, 1, 12, 20, 0.050000),
                Listing::EnchantedItem("minecraft:iron_axe", 1, 3, 10, 0.200000),
                Listing::EnchantedItem("minecraft:iron_shovel", 2, 3, 10, 0.200000),
                Listing::EnchantedItem("minecraft:iron_pickaxe", 3, 3, 10, 0.200000),
                Listing::Items("minecraft:diamond_hoe", 1, 4, 3, 10, 0.200000),
            ],
            &[
                Listing::Buy("minecraft:diamond", 1, 1, 12, 30, 0.050000),
                Listing::EnchantedItem("minecraft:diamond_axe", 12, 3, 15, 0.200000),
                Listing::EnchantedItem("minecraft:diamond_shovel", 5, 3, 15, 0.200000),
            ],
            &[Listing::EnchantedItem(
                "minecraft:diamond_pickaxe",
                13,
                3,
                30,
                0.200000,
            )],
        ],
    ),
    (
        "minecraft:weaponsmith",
        &[
            &[
                Listing::Buy("minecraft:coal", 15, 1, 16, 2, 0.050000),
                Listing::Items("minecraft:iron_axe", 1, 3, 12, 1, 0.200000),
                Listing::EnchantedItem("minecraft:iron_sword", 2, 3, 1, 0.050000),
            ],
            &[
                Listing::Buy("minecraft:iron_ingot", 4, 1, 12, 10, 0.050000),
                Listing::Items("minecraft:bell", 1, 36, 12, 5, 0.200000),
            ],
            &[Listing::Buy("minecraft:flint", 24, 1, 12, 20, 0.050000)],
            &[
                Listing::Buy("minecraft:diamond", 1, 1, 12, 30, 0.050000),
                Listing::EnchantedItem("minecraft:diamond_axe", 12, 3, 15, 0.200000),
            ],
            &[Listing::EnchantedItem(
                "minecraft:diamond_sword",
                8,
                3,
                30,
                0.200000,
            )],
        ],
    ),
];

const WANDERING_COMMON: &[Listing] = &[
    Listing::Items("minecraft:sea_pickle", 1, 2, 5, 1, 0.050000),
    Listing::Items("minecraft:slime_ball", 1, 4, 5, 1, 0.050000),
    Listing::Items("minecraft:glowstone", 1, 2, 5, 1, 0.050000),
    Listing::Items("minecraft:nautilus_shell", 1, 5, 5, 1, 0.050000),
    Listing::Items("minecraft:fern", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:sugar_cane", 1, 1, 8, 1, 0.050000),
    Listing::Items("minecraft:pumpkin", 1, 1, 4, 1, 0.050000),
    Listing::Items("minecraft:kelp", 1, 3, 12, 1, 0.050000),
    Listing::Items("minecraft:cactus", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:dandelion", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:poppy", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:blue_orchid", 1, 1, 8, 1, 0.050000),
    Listing::Items("minecraft:allium", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:azure_bluet", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:red_tulip", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:orange_tulip", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:white_tulip", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:pink_tulip", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:oxeye_daisy", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:cornflower", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:lily_of_the_valley", 1, 1, 7, 1, 0.050000),
    Listing::Items("minecraft:wheat_seeds", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:beetroot_seeds", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:pumpkin_seeds", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:melon_seeds", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:acacia_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:birch_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:dark_oak_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:jungle_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:oak_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:spruce_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:cherry_sapling", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:mangrove_propagule", 1, 5, 8, 1, 0.050000),
    Listing::Items("minecraft:red_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:white_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:blue_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:pink_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:black_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:green_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:light_gray_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:magenta_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:yellow_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:gray_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:purple_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:light_blue_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:lime_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:orange_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:brown_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:cyan_dye", 3, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:brain_coral_block", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:bubble_coral_block", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:fire_coral_block", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:horn_coral_block", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:tube_coral_block", 1, 3, 8, 1, 0.050000),
    Listing::Items("minecraft:vine", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:brown_mushroom", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:red_mushroom", 1, 1, 12, 1, 0.050000),
    Listing::Items("minecraft:lily_pad", 2, 1, 5, 1, 0.050000),
    Listing::Items("minecraft:small_dripleaf", 2, 1, 5, 1, 0.050000),
    Listing::Items("minecraft:sand", 8, 1, 8, 1, 0.050000),
    Listing::Items("minecraft:red_sand", 4, 1, 6, 1, 0.050000),
    Listing::Items("minecraft:pointed_dripstone", 2, 1, 5, 1, 0.050000),
    Listing::Items("minecraft:rooted_dirt", 2, 1, 5, 1, 0.050000),
    Listing::Items("minecraft:moss_block", 2, 1, 5, 1, 0.050000),
];

const WANDERING_UNCOMMON: &[Listing] = &[
    Listing::Items("minecraft:tropical_fish_bucket", 1, 5, 4, 1, 0.050000),
    Listing::Items("minecraft:pufferfish_bucket", 1, 5, 4, 1, 0.050000),
    Listing::Items("minecraft:packed_ice", 1, 3, 6, 1, 0.050000),
    Listing::Items("minecraft:blue_ice", 1, 6, 6, 1, 0.050000),
    Listing::Items("minecraft:gunpowder", 1, 1, 8, 1, 0.050000),
    Listing::Items("minecraft:podzol", 3, 3, 6, 1, 0.050000),
];

/// The built-in 1.21.1 trade registries and their synthetic trade sets.
pub fn builtin() -> TradeData {
    let mut trades: Vec<Option<VillagerTrade>> = Vec::new();
    let mut sets = HashMap::new();
    let mut add_set = |key: String, listings: &[Listing], amount: i32, sequence: Option<String>| {
        let mut ids = Vec::new();
        for &l in listings {
            let expanded = build(l);
            for trade in expanded {
                ids.push(u32::try_from(trades.len()).unwrap_or(u32::MAX));
                trades.push(Some(trade));
            }
        }
        sets.insert(
            key,
            TradeSet {
                trades: ids,
                amount: LootInt::constant(amount),
                allow_duplicates: false,
                random_sequence: sequence,
            },
        );
    };
    for &(profession, levels) in PROFESSIONS {
        let name = profession.strip_prefix("minecraft:").unwrap_or(profession);
        for (level, listings) in (1..=5).zip(levels) {
            let key = format!("minecraft:{name}/level_{level}");
            add_set(
                key.clone(),
                listings,
                i32::try_from(listings.len()).unwrap_or(0),
                Some(format!("minecraft:trade_set/{name}/level_{level}")),
            );
        }
    }
    add_set("minecraft:wandering_trader_buying".to_owned(), &[], 0, None);
    add_set(
        "minecraft:wandering_trader_uncommon".to_owned(),
        WANDERING_UNCOMMON,
        1,
        None,
    );
    add_set(
        "minecraft:wandering_trader_common".to_owned(),
        WANDERING_COMMON,
        5,
        None,
    );
    TradeData { trades, sets }
}
