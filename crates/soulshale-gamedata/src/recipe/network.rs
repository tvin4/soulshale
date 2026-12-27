//! The 1.21.1 `update_recipes` wire format: `ClientboundUpdateRecipesPacket` sends every
//! recipe of the `RecipeManager`: a list of `ResourceLocation` + `Recipe` stream codec. The
//! stream codecs of the 23 built-in serializers of 1.21.1 are encoded here from the typed
//! recipe tables, so the client gets a complete recipe book and knows every crafting grid.

use super::book::RecipeInfo;
use super::{Cooking, CookingKind, Crafting, CraftingRecipe, Ingredient, Recipes, Smithing};
use soulshale_item::item::ItemStack;
use soulshale_protocol::codec::{Encode, write_len, write_str, write_varint};

/// `CraftingBookCategory` ids (`building`, `redstone`, `equipment`, `misc`).
fn crafting_category(info: &RecipeInfo) -> i32 {
    match info.category.as_deref() {
        Some("building") => 0,
        Some("redstone") => 1,
        Some("equipment") => 2,
        _ => 3,
    }
}

/// `CookingBookCategory` ids (`food`, `blocks`, `misc`).
fn cooking_category(info: &RecipeInfo) -> i32 {
    match info.category.as_deref() {
        Some("food") => 0,
        Some("blocks") => 1,
        _ => 2,
    }
}

/// `Ingredient.CONTENTS_STREAM_CODEC` = `ItemStack.LIST_STREAM_CODEC`: a VarInt list count
/// then an `ItemStack.STREAM_CODEC` (count 1, item id, empty component patch) per item.
/// The empty ingredient of a shaped recipe's empty cell is the empty list.
fn ingredient(out: &mut Vec<u8>, ingredient: &Ingredient) {
    let set = ingredient.wire();
    write_len(out, set.items.len());
    for &item in &set.items {
        ItemStack::new(item, 1).encode(out);
    }
}

/// The payload of `SimpleCraftingRecipeSerializer`: its book category only.
fn simple_crafting(out: &mut Vec<u8>, info: &RecipeInfo) {
    write_varint(out, crafting_category(info));
}

/// Group, category and result of shaped/shapeless crafting.
fn crafting_header(out: &mut Vec<u8>, info: &RecipeInfo) {
    write_str(out, info.group.as_deref().unwrap_or(""));
    write_varint(out, crafting_category(info));
}

/// Writes the recipe and its serializer id; `false` when the crafting kind has no 1.21.1
/// serializer (the 26.x data-driven `crafting_transmute`).
fn crafting(out: &mut Vec<u8>, recipe: &CraftingRecipe, info: &RecipeInfo) -> bool {
    match &recipe.kind {
        Crafting::Shaped {
            width,
            height,
            cells,
            ingredients,
            result,
            ..
        } => {
            write_varint(out, 0);
            crafting_header(out, info);
            write_varint(out, i32::try_from(*width).unwrap_or(0));
            write_varint(out, i32::try_from(*height).unwrap_or(0));
            for cell in cells.iter() {
                match cell.and_then(|i| ingredients.get(i)) {
                    Some(ing) => ingredient(out, ing),
                    None => write_len(out, 0),
                }
            }
            result.encode(out);
            out.push(u8::from(info.notify));
            true
        }
        Crafting::Shapeless {
            ingredients,
            result,
        } => {
            write_varint(out, 1);
            crafting_header(out, info);
            write_len(out, ingredients.len());
            for ing in ingredients {
                ingredient(out, ing);
            }
            result.encode(out);
            true
        }
        Crafting::Dye { .. } => {
            write_varint(out, 2); // crafting_special_armordye
            simple_crafting(out, info);
            true
        }
        Crafting::BookCloning { .. } => {
            write_varint(out, 3); // crafting_special_bookcloning
            simple_crafting(out, info);
            true
        }
        Crafting::MapCloning => {
            write_varint(out, 4); // crafting_special_mapcloning
            simple_crafting(out, info);
            true
        }
        Crafting::MapExtending { .. } => {
            write_varint(out, 5); // crafting_special_mapextending
            simple_crafting(out, info);
            true
        }
        Crafting::FireworkRocket { .. } => {
            write_varint(out, 6); // crafting_special_firework_rocket
            simple_crafting(out, info);
            true
        }
        Crafting::FireworkStar { .. } => {
            write_varint(out, 7); // crafting_special_firework_star
            simple_crafting(out, info);
            true
        }
        Crafting::FireworkStarFade { .. } => {
            write_varint(out, 8); // crafting_special_firework_star_fade
            simple_crafting(out, info);
            true
        }
        Crafting::Imbue { .. } => {
            write_varint(out, 9); // crafting_special_tippedarrow
            simple_crafting(out, info);
            true
        }
        Crafting::BannerDuplicate { .. } => {
            write_varint(out, 10); // crafting_special_bannerduplicate
            simple_crafting(out, info);
            true
        }
        Crafting::ShieldDecoration { .. } => {
            write_varint(out, 11); // crafting_special_shielddecoration
            simple_crafting(out, info);
            true
        }
        Crafting::ShulkerBoxColoring => {
            write_varint(out, 12); // crafting_special_shulkerboxcoloring
            simple_crafting(out, info);
            true
        }
        Crafting::SuspiciousStew { .. } => {
            write_varint(out, 13); // crafting_special_suspiciousstew
            simple_crafting(out, info);
            true
        }
        Crafting::RepairItem => {
            write_varint(out, 14); // crafting_special_repairitem
            simple_crafting(out, info);
            true
        }
        Crafting::DecoratedPot { .. } => {
            write_varint(out, 22); // crafting_decorated_pot
            simple_crafting(out, info);
            true
        }
        Crafting::Transmute { .. } => false,
    }
}

fn cooking(out: &mut Vec<u8>, recipe: &Cooking, info: &RecipeInfo) {
    let serializer = match recipe.kind {
        CookingKind::Smelting => 15,
        CookingKind::Blasting => 16,
        CookingKind::Smoking => 17,
        CookingKind::Campfire => 18,
    };
    write_varint(out, serializer);
    write_str(out, info.group.as_deref().unwrap_or(""));
    write_varint(out, cooking_category(info));
    ingredient(out, &recipe.ingredient);
    recipe.result.encode(out);
    recipe.experience.encode(out);
    write_varint(out, recipe.cooking_time);
}

/// Appends the complete recipe list body (`ClientboundUpdateRecipesPacket` after the packet
/// id): the VarInt recipe count and each id + serializer id + serializer payload.
pub fn encode_update_recipes(recipes: &Recipes, out: &mut Vec<u8>) {
    let default = RecipeInfo {
        group: None,
        category: None,
        notify: true,
    };
    let info = |id: &str| recipes.info.get(id).unwrap_or(&default);

    let mut body = Vec::with_capacity(128 * 1024);
    let mut count: i32 = 0;
    let mut add = |body: &mut Vec<u8>, entry: &[u8]| {
        count = count.saturating_add(1);
        body.extend_from_slice(entry);
    };

    for recipe in &recipes.crafting {
        let mut entry = Vec::new();
        write_str(&mut entry, &recipe.id);
        if crafting(&mut entry, recipe, info(&recipe.id)) {
            add(&mut body, &entry);
        }
    }
    for recipe in &recipes.cooking {
        let mut entry = Vec::new();
        write_str(&mut entry, &recipe.id);
        cooking(&mut entry, recipe, info(&recipe.id));
        add(&mut body, &entry);
    }
    for recipe in &recipes.stonecutting {
        let info = info(&recipe.id);
        let mut entry = Vec::new();
        write_str(&mut entry, &recipe.id);
        write_varint(&mut entry, 19);
        write_str(&mut entry, info.group.as_deref().unwrap_or(""));
        ingredient(&mut entry, &recipe.ingredient);
        recipe.result.encode(&mut entry);
        add(&mut body, &entry);
    }
    for (id, recipe) in &recipes.smithing {
        let mut entry = Vec::new();
        write_str(&mut entry, id);
        match recipe {
            Smithing::Transform {
                template,
                base,
                addition,
                result,
            } => {
                write_varint(&mut entry, 20);
                for ing in [template, base, addition] {
                    match ing {
                        Some(ing) => ingredient(&mut entry, ing),
                        None => write_len(&mut entry, 0),
                    }
                }
                result.encode(&mut entry);
            }
            Smithing::Trim {
                template,
                base,
                addition,
                ..
            } => {
                write_varint(&mut entry, 21);
                for ing in [template, base, addition] {
                    ingredient(&mut entry, ing);
                }
            }
        }
        add(&mut body, &entry);
    }
    write_varint(out, count);
    out.extend_from_slice(&body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_vanilla_recipe_list() {
        let data = crate::test_support::vanilla_data();
        let packet = data.recipes.update_packet();
        let raw = &packet.raw;
        let mut r = soulshale_protocol::codec::Reader::new(raw);
        assert_eq!(r.varint().expect("recipe count"), 1290);
        // The captured 1.21.1 Vanilla packet body is 108270 bytes; order differs (the client
        // receives a map), but all 1290 recipes produce the same total payload size.
        assert_eq!(raw.len(), 108_270);
    }
}
