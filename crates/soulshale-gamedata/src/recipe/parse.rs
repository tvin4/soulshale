//! Parsing of recipe JSON: ingredients, results, components and shaped patterns.

use super::{Crafting, Ingredient, PatchEntry};
use serde_json::Value;
use soulshale_data::names;
use soulshale_data::registry::{HolderSetRef, ITEM, MOB_EFFECT};
use soulshale_item::item::ItemStack;
use soulshale_protocol::codec::write_varint;
use soulshale_protocol::components::ids as components;
use std::collections::HashMap;

pub(super) fn item_id(name: &str) -> Result<u16, String> {
    ITEM.id(name).ok_or_else(|| format!("unknown item {name}"))
}

pub(super) fn count_of(v: &Value) -> i32 {
    v.get("count")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(1)
}

/// The ingredient key of plugin recipes' exact stacks (Bukkit's `ExactChoice`), which no
/// Vanilla recipe file has: `{"soulshale:stacks": ["<item stack SNBT>", ...]}`. SNBT keeps the
/// components' NBT types, which matching compares.
pub const EXACT_STACKS: &str = "soulshale:stacks";

/// The most exact stacks of one ingredient.
const MAX_EXACT_STACKS: usize = 256;

/// An ingredient of exact stacks ([`EXACT_STACKS`]).
fn exact_ingredient(list: &Value) -> Result<Ingredient, String> {
    let list = list.as_array().ok_or("bad exact stacks")?;
    if list.is_empty() || list.len() > MAX_EXACT_STACKS {
        return Err("bad number of exact stacks".to_owned());
    }
    let mut stacks = Vec::with_capacity(list.len());
    for e in list {
        let snbt = e.as_str().ok_or("bad exact stack")?;
        let c = soulshale_nbt::snbt::parse_compound(snbt)
            .map_err(|e| format!("exact stack SNBT: {e}"))?;
        let stack = soulshale_item::item_nbt::stack_from_nbt(&c);
        if stack.is_empty() {
            return Err("empty or unknown exact stack".to_owned());
        }
        stacks.push(stack);
    }
    let mut items: Vec<u16> = stacks.iter().map(|s| s.item).collect();
    items.sort_unstable();
    items.dedup();
    Ok(Ingredient {
        items: items.into_boxed_slice(),
        tag: None,
        listed: None,
        exact: Some(stacks.into_boxed_slice()),
    })
}

/// One 1.21.1 ingredient entry: `{"item": "id"}` or `{"tag": "id"}` (also accepts the
/// legacy bare `"id"` / `"#tag"` strings).
enum Entry {
    Item(u16),
    Tag(Box<str>, Vec<u16>),
}

fn ingredient_entry(
    v: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<Entry, String> {
    let look_tag = |t: &str| -> Result<Vec<u16>, String> {
        tag(t).ok_or_else(|| format!("Missing tag: '{t}' in 'minecraft:item'"))
    };
    match v {
        Value::String(s) => match HolderSetRef::parse(s) {
            HolderSetRef::Tag(t) => {
                let t: Box<str> = t.into();
                let items = look_tag(&t)?;
                Ok(Entry::Tag(t, items))
            }
            HolderSetRef::Id(_) => Ok(Entry::Item(item_id(s)?)),
        },
        Value::Object(o) => {
            if let Some(item) = o.get("item") {
                let name = item
                    .as_str()
                    .ok_or_else(|| format!("ingredient item is not a string: {item}"))?;
                return Ok(Entry::Item(item_id(name)?));
            }
            if let Some(t) = o.get("tag") {
                let name = t
                    .as_str()
                    .ok_or_else(|| format!("ingredient tag is not a string: {t}"))?;
                let raw = format!("#{}", name.trim_start_matches('#'));
                let parsed = HolderSetRef::parse(&raw);
                let HolderSetRef::Tag(t) = parsed else {
                    return Err(format!("invalid ingredient tag: {name}"));
                };
                let t: Box<str> = t.into();
                let items = look_tag(&t)?;
                return Ok(Entry::Tag(t, items));
            }
            Err(format!("ingredient is not an item or tag entry: {v}"))
        }
        _ => Err(format!("ingredient entry is not an object: {v}")),
    }
}

/// An `Ingredient` (a holder set of items, `Ingredient.CODEC` of 1.21.1): a single
/// `{"item"}`/`{"tag"}` entry, a list of them, or the legacy `"id"`/`"#tag"`/id-list forms;
/// for plugin recipes also exact stacks ([`EXACT_STACKS`]).
pub(super) fn ingredient(
    v: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<Ingredient, String> {
    if let Some(list) = v.get(EXACT_STACKS) {
        return exact_ingredient(list);
    }
    let entries: Vec<Entry> = match v {
        Value::Array(list) => {
            if list.is_empty() {
                return Err("empty ingredient".to_owned());
            }
            list.iter()
                .map(|e| ingredient_entry(e, tag))
                .collect::<Result<_, _>>()?
        }
        other => vec![ingredient_entry(other, tag)?],
    };
    let single = entries.len() == 1;
    let mut raw_order: Vec<u16> = Vec::new();
    let mut items: Vec<u16> = Vec::new();
    let mut tag_name: Option<Box<str>> = None;
    for entry in entries {
        match entry {
            Entry::Item(id) => {
                raw_order.push(id);
                items.push(id);
            }
            Entry::Tag(t, list) => {
                if single {
                    tag_name = Some(t);
                }
                raw_order.extend_from_slice(&list);
                items.extend_from_slice(&list);
            }
        }
    }
    items.retain(|&i| i != 0);
    let stored = tag_name.is_none().then(|| raw_order.clone());
    items.sort_unstable();
    items.dedup();
    if items.is_empty() && tag_name.is_none() {
        return Err("empty ingredient".to_owned());
    }
    Ok(Ingredient {
        listed: stored
            .filter(|stored| *stored != items)
            .map(Vec::into_boxed_slice),
        items: items.into_boxed_slice(),
        tag: tag_name,
        exact: None,
    })
}

/// A fixed ingredient of qualified item ids (the hardcoded ingredients of 1.21.1
/// `CustomRecipe`s).
pub(super) fn fixed_ingredient(names: &[&str]) -> Result<Ingredient, String> {
    let mut listed = Vec::with_capacity(names.len());
    for name in names {
        listed.push(item_id(name)?);
    }
    listed.retain(|&i| i != 0);
    if listed.is_empty() {
        return Err("empty ingredient".to_owned());
    }
    let mut items = listed.clone();
    items.sort_unstable();
    items.dedup();
    Ok(Ingredient {
        listed: (listed != items).then(|| listed.into_boxed_slice()),
        items: items.into_boxed_slice(),
        tag: None,
        exact: None,
    })
}

/// All 16 dye items in `DyeColor` order (`DyeItem` had no item tag in 1.21.1).
pub(super) fn all_dyes() -> Result<Ingredient, String> {
    const NAMES: [&str; 16] = [
        "white",
        "orange",
        "magenta",
        "light_blue",
        "yellow",
        "lime",
        "pink",
        "gray",
        "light_gray",
        "cyan",
        "purple",
        "blue",
        "brown",
        "green",
        "red",
        "black",
    ];
    let names: Vec<String> = NAMES
        .iter()
        .map(|n| format!("minecraft:{n}_dye"))
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    fixed_ingredient(&refs)
}

/// An `ItemStackTemplate`: `{"id", "count", "components"}`.
pub(super) fn result(v: &Value) -> Result<ItemStack, String> {
    let id = match v {
        Value::String(s) => s.as_str(),
        _ => v.get("id").and_then(Value::as_str).ok_or("no result id")?,
    };
    let mut stack = ItemStack::new(item_id(id)?, count_of(v));
    if let Some(Value::Object(comps)) = v.get("components") {
        for (key, value) in comps {
            match key.as_str() {
                crate::compat::data_component_type::SUSPICIOUS_STEW_EFFECTS => {
                    let list = value.as_array().ok_or("bad stew effects")?;
                    let mut bytes = Vec::new();
                    write_varint(&mut bytes, i32::try_from(list.len()).unwrap_or(0));
                    for e in list {
                        let effect = e
                            .get("id")
                            .and_then(Value::as_str)
                            .and_then(|n| MOB_EFFECT.id(n))
                            .ok_or("unknown effect")?;
                        write_varint(&mut bytes, i32::from(effect));
                        let duration = e
                            .get("duration")
                            .and_then(Value::as_i64)
                            .and_then(|n| i32::try_from(n).ok())
                            .unwrap_or(160);
                        write_varint(&mut bytes, duration);
                    }
                    stack.set_component(
                        components::SUSPICIOUS_STEW_EFFECTS,
                        bytes.into_boxed_slice(),
                    );
                }
                other => result_component(&mut stack, other, value)?,
            }
        }
    }
    Ok(stack)
}

/// One entry of a result's `DataComponentPatch` (`!name` removes a default component).
fn result_component(stack: &mut ItemStack, key: &str, value: &Value) -> Result<(), String> {
    match patch_entry(key, value)? {
        (t, None) => stack.remove_component(t),
        (t, Some(wire)) => stack.set_component(t, wire),
    }
    Ok(())
}

/// A `DataComponentPatch` entry: the type and its wire value, `None` for a removal.
fn patch_entry(key: &str, value: &Value) -> Result<PatchEntry, String> {
    use soulshale_protocol::components_nbt as conv;
    let unknown = || format!("unknown component {key}");
    if let Some(name) = key.strip_prefix('!') {
        return Ok((conv::type_by_name(name).ok_or_else(unknown)?, None));
    }
    let t = conv::type_by_name(key).ok_or_else(unknown)?;
    let wire = soulshale_item::item_nbt::component_from_nbt(
        t,
        &soulshale_item::item_nbt::component_json_to_nbt(t, value),
    )
    .ok_or_else(|| format!("unsupported result component {key}"))?;
    Ok((t, Some(wire)))
}

/// The `components` of a `TransmuteResult` (`DataComponentPatch`), `None` without any.
pub(super) fn transmute_components(v: &Value) -> Result<Option<Box<[PatchEntry]>>, String> {
    let Some(Value::Object(comps)) = v.get("components") else {
        return Ok(None);
    };
    let list = comps
        .iter()
        .map(|(k, v)| patch_entry(k, v))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((!list.is_empty()).then(|| list.into_boxed_slice()))
}

/// `ShapedRecipePattern` from its key and pattern rows, shrunk to the used area.
pub(super) fn shaped(
    json: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<Crafting, String> {
    let rows: Vec<Vec<char>> = json
        .get("pattern")
        .and_then(Value::as_array)
        .ok_or("no pattern")?
        .iter()
        .map(|r| r.as_str().map(|s| s.chars().collect()).ok_or("bad row"))
        .collect::<Result<_, _>>()?;
    let keys = json.get("key").and_then(Value::as_object).ok_or("no key")?;
    let mut ingredients = Vec::new();
    let mut by_char = HashMap::new();
    for (k, v) in keys {
        let c = k.chars().next().ok_or("bad key")?;
        by_char.insert(c, ingredients.len());
        ingredients.push(ingredient(v, tag)?);
    }
    let width_full = rows.iter().map(Vec::len).max().unwrap_or(0);
    let used = |c: char| c != ' ';
    let first_col = (0..width_full)
        .find(|&x| rows.iter().any(|r| r.get(x).is_some_and(|&c| used(c))))
        .ok_or("empty pattern")?;
    let last_col = (0..width_full)
        .rev()
        .find(|&x| rows.iter().any(|r| r.get(x).is_some_and(|&c| used(c))))
        .unwrap_or(first_col);
    let first_row = rows
        .iter()
        .position(|r| r.iter().any(|&c| used(c)))
        .ok_or("empty pattern")?;
    let last_row = rows
        .iter()
        .rposition(|r| r.iter().any(|&c| used(c)))
        .unwrap_or(first_row);
    let width = last_col - first_col + 1;
    let height = last_row - first_row + 1;
    let mut cells = Vec::with_capacity(width * height);
    for row in rows.get(first_row..=last_row).unwrap_or_default() {
        for x in first_col..=last_col {
            let c = row.get(x).copied().unwrap_or(' ');
            cells.push(if used(c) {
                Some(*by_char.get(&c).ok_or_else(|| format!("unknown key {c}"))?)
            } else {
                None
            });
        }
    }
    let symmetrical = (0..height).all(|y| {
        (0..width / 2).all(|x| cells.get(x + y * width) == cells.get(width - x - 1 + y * width))
    });
    Ok(Crafting::Shaped {
        width,
        height,
        cells: cells.into_boxed_slice(),
        ingredients,
        symmetrical,
        result: result(json.get("result").ok_or("no result")?)?,
    })
}

/// Evaluates context int and float providers for furnace fuels: numbers, references,
/// `div`, `conditional` with the `block/fast_cooking` predicate.
pub(super) struct ProviderContext<'a> {
    pub(super) ints: &'a HashMap<String, Value>,
    pub(super) floats: &'a HashMap<String, Value>,
    /// The furnace is a blast furnace or smoker.
    pub(super) fast: bool,
}

impl ProviderContext<'_> {
    fn condition(&self, v: &Value) -> bool {
        match v.as_str() {
            Some(crate::compat::predicate::BLOCK_FAST_COOKING) => self.fast,
            _ => false,
        }
    }

    pub(super) fn int(&self, v: &Value, depth: u32) -> i32 {
        if depth > 16 {
            return 0;
        }
        match v {
            Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or(0),
            Value::String(id) => self
                .ints
                .get(id)
                .map_or(0, |v| self.int(v, depth.saturating_add(1))),
            Value::Object(_) => match v.get("type").and_then(Value::as_str) {
                Some(crate::compat::context_int_provider_type::DIV) => {
                    let left = v.get("left").map_or(0, |l| self.int(l, depth + 1));
                    let right = v.get("right").map_or(1, |r| self.int(r, depth + 1));
                    if right == 0 { 0 } else { left / right }
                }
                Some(crate::compat::context_int_provider_type::CONDITIONAL) => {
                    let branch = if v.get("condition").is_some_and(|c| self.condition(c)) {
                        "on_true"
                    } else {
                        "on_false"
                    };
                    v.get(branch).map_or(0, |b| self.int(b, depth + 1))
                }
                Some(crate::compat::context_int_provider_type::CONSTANT) => {
                    v.get("value").map_or(0, |b| self.int(b, depth + 1))
                }
                _ => 0,
            },
            _ => 0,
        }
    }

    pub(super) fn float(&self, v: &Value, depth: u32) -> f32 {
        if depth > 16 {
            return 1.0;
        }
        #[allow(clippy::cast_possible_truncation, reason = "Java's primitive cast")]
        match v {
            Value::Number(n) => n.as_f64().unwrap_or(1.0) as f32,
            Value::String(id) => self
                .floats
                .get(id)
                .map_or(1.0, |v| self.float(v, depth.saturating_add(1))),
            Value::Object(_) => match v.get("type").and_then(Value::as_str) {
                Some(crate::compat::context_int_provider_type::CONDITIONAL) => {
                    let branch = if v.get("condition").is_some_and(|c| self.condition(c)) {
                        "on_true"
                    } else {
                        "on_false"
                    };
                    v.get(branch).map_or(1.0, |b| self.float(b, depth + 1))
                }
                Some(crate::compat::context_int_provider_type::CONSTANT) => {
                    v.get("value").map_or(1.0, |b| self.float(b, depth + 1))
                }
                _ => 1.0,
            },
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A direct list goes out as listed (Vanilla's `HolderSet.direct`); matching uses the
    /// sorted set.
    #[test]
    fn listed_ingredient_keeps_its_order() {
        let listed = serde_json::json!(["minecraft:iron_pickaxe", "minecraft:iron_shovel"]);
        let ingredient = ingredient(&listed, &|_| None).unwrap();
        let (pickaxe, shovel) = (
            item_id("minecraft:iron_pickaxe").unwrap(),
            item_id("minecraft:iron_shovel").unwrap(),
        );
        assert!(shovel < pickaxe);
        assert_eq!(&*ingredient.wire().items, &[pickaxe, shovel]);
        assert_eq!(ingredient.items(), &[shovel, pickaxe]);
    }

    /// A tag without a namespace (`"#netherite_tool_materials"`) is a `minecraft` tag, as in
    /// Vanilla's `TagKey` codec.
    #[test]
    fn tag_without_namespace_is_a_minecraft_tag() {
        let ingot = item_id("minecraft:netherite_ingot").unwrap();
        let tag = |t: &str| (t == "minecraft:netherite_tool_materials").then(|| vec![ingot]);
        let bare = serde_json::json!("#netherite_tool_materials");
        let ingredient = ingredient(&bare, &tag).unwrap();
        assert_eq!(ingredient.items(), &[ingot]);
    }

    /// An existing but empty tag loads as an ingredient that never matches; a missing tag and
    /// an empty list fail, as `Ingredient.CODEC` does.
    #[test]
    fn empty_tag_loads_and_missing_tag_fails() {
        let tag = |t: &str| (t == "minecraft:empty").then(Vec::new);
        let empty = ingredient(&serde_json::json!("#empty"), &tag).unwrap();
        assert!(empty.is_empty());
        assert!(!empty.test(&ItemStack::new(1, 1)));
        let missing = ingredient(&serde_json::json!("#minecraft:missing"), &tag).unwrap_err();
        assert_eq!(
            missing,
            "Missing tag: 'minecraft:missing' in 'minecraft:item'"
        );
        assert!(ingredient(&serde_json::json!([]), &tag).is_err());
    }

    /// Exact stacks (plugins' `ExactChoice`) match the same item with the same components,
    /// whatever its count, and not the plain item.
    #[test]
    fn exact_stacks_match_their_components() {
        let named =
            r#"{id:"minecraft:diamond",count:1,components:{"minecraft:custom_data":{eco:1b}}}"#;
        let exact = serde_json::json!({ "soulshale:stacks": [named] });
        let ingredient = ingredient(&exact, &|_| None).unwrap();
        let compound = soulshale_nbt::snbt::parse_compound(named).unwrap();
        let mut stack = soulshale_item::item_nbt::stack_from_nbt(&compound);
        stack.count = 5;
        assert!(ingredient.test(&stack));
        assert!(!ingredient.test(&ItemStack::new(stack.item, 1)));
        assert_eq!(ingredient.items(), &[stack.item]);
    }
}
