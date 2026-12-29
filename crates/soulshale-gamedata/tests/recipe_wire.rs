//! The 1.21.1 `update_recipes` payload carries client registry ids: the ingredients and
//! results of modded items are remapped to the official client item ids.

use soulshale_data::dynamic;
use soulshale_gamedata::recipe::Recipes;
use soulshale_protocol::codec::Reader;

#[test]
fn update_recipes_remaps_modded_item_ids() {
    let ingredient =
        dynamic::register_item("modtest:wire_ingredient").unwrap_or_else(|e| panic!("{e}"));
    let result = dynamic::register_item("modtest:wire_result").unwrap_or_else(|e| panic!("{e}"));
    let wire_ingredient = 900u16;
    let wire_result = 950u16;
    dynamic::set_wire_item(ingredient.0, wire_ingredient);
    dynamic::set_wire_item(result.0, wire_result);
    let recipe = serde_json::json!({
        "type": "minecraft:crafting_shaped",
        "category": "misc",
        "key": { "A": { "item": "modtest:wire_ingredient" } },
        "pattern": ["A"],
        "result": { "id": "modtest:wire_result", "count": 1 }
    });
    let recipes = Recipes::load_with(
        &[],
        &|_| None,
        &[("modtest:wire_recipe".to_owned(), recipe)],
    );
    assert!(recipes.contains("modtest:wire_recipe"));
    let packet = recipes.update_packet();
    let mut r = Reader::new(&packet.raw);
    assert_eq!(r.varint().expect("count"), 1);
    assert_eq!(r.string(256).expect("id"), "modtest:wire_recipe");
    assert_eq!(r.varint().expect("serializer"), 0); // crafting_shaped
    assert_eq!(r.string(256).expect("group"), "");
    assert_eq!(r.varint().expect("category"), 3); // misc
    assert_eq!(r.varint().expect("width"), 1);
    assert_eq!(r.varint().expect("height"), 1);
    // The cell's ingredient: a list of one item stack (count, item, empty patch).
    assert_eq!(r.varint().expect("ingredient count"), 1);
    assert_eq!(r.varint().expect("stack count"), 1);
    assert_eq!(
        r.varint().expect("ingredient item"),
        i32::from(wire_ingredient)
    );
    assert_eq!(r.varint().expect("added"), 0);
    assert_eq!(r.varint().expect("removed"), 0);
    // The result stack.
    assert_eq!(r.varint().expect("result count"), 1);
    assert_eq!(r.varint().expect("result item"), i32::from(wire_result));
    assert_eq!(r.varint().expect("added"), 0);
    assert_eq!(r.varint().expect("removed"), 0);
    assert_eq!(r.u8().expect("notify"), 1);
    assert_eq!(r.remaining(), 0);
}
