//! Create's processing recipes (`create:milling`, `create:crushing`, `create:pressing`,
//! `create:haunting`, `create:splashing`, `create:cutting`), read from the recipe files of mod
//! jars. Their JSON is Create's `ProcessingRecipe`: an `ingredients` list, a `processing_time`
//! in ticks (default 100) and a `results` list with a count and a chance per output.
//!
//! Ingredients are 1.21.1 ingredients (`{"item": ...}`, `{"tag": ...}` or a list of those) and
//! NeoForge's `neoforge:compound` wrapper around a list of such entries.

use super::{Ingredient, Recipes};
use serde_json::Value;
use soulshale_base::random::RandomSource;
use soulshale_item::item::ItemStack;

/// The Create processing recipe types the native server implements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProcessingKind {
    Milling,
    Crushing,
    Pressing,
    Haunting,
    Splashing,
    Cutting,
}

impl ProcessingKind {
    /// The kind of a Create recipe `type` (`create:milling`, ...), `None` for the other Create
    /// serializers.
    pub fn from_type(kind: &str) -> Option<Self> {
        match kind {
            "create:milling" => Some(Self::Milling),
            "create:crushing" => Some(Self::Crushing),
            "create:pressing" => Some(Self::Pressing),
            "create:haunting" => Some(Self::Haunting),
            "create:splashing" => Some(Self::Splashing),
            "create:cutting" => Some(Self::Cutting),
            _ => None,
        }
    }

    /// The recipe `type` name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Milling => "create:milling",
            Self::Crushing => "create:crushing",
            Self::Pressing => "create:pressing",
            Self::Haunting => "create:haunting",
            Self::Splashing => "create:splashing",
            Self::Cutting => "create:cutting",
        }
    }
}

/// One output of a Create processing recipe (`ProcessingOutput`): an item, a count and the
/// chance that it is produced.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessingResult {
    pub item: u16,
    pub count: i32,
    pub chance: f32,
}

/// A Create processing recipe.
#[derive(Clone, Debug)]
pub struct ProcessingRecipe {
    pub id: String,
    pub kind: ProcessingKind,
    /// The input ingredients: one stack for the standard processing recipes.
    pub ingredients: Vec<Ingredient>,
    /// `processing_time`: ticks at speed 16 (Create's default when the file omits it: 100).
    pub processing_time: i32,
    /// The item outputs (fluid outputs are skipped until fluids are supported).
    pub results: Vec<ProcessingResult>,
}

impl ProcessingRecipe {
    /// Whether the single input `stack` matches this recipe (one ingredient).
    pub fn matches_input(&self, stack: &ItemStack) -> bool {
        self.ingredients.len() == 1 && self.ingredients[0].test(stack)
    }

    /// `ProcessingRecipe.rollResults`: each output rolls its chance (1 always succeeds) and
    /// yields its stack (`ItemStack.EMPTY` when the roll misses).
    pub fn roll_results(&self, random: &mut impl RandomSource) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for result in &self.results {
            let roll = random.next_float();
            if result.chance < 1.0 && roll > result.chance {
                continue;
            }
            if result.count > 0 && result.item != 0 {
                out.push(ItemStack::new(result.item, result.count));
            }
        }
        out
    }
}

impl Recipes {
    /// The first Create processing recipe of `kind` matching the single input `stack`, in id
    /// order (Create's `RecipeManager` order).
    pub fn find_processing(
        &self,
        kind: ProcessingKind,
        stack: &ItemStack,
    ) -> Option<&ProcessingRecipe> {
        self.create_processing
            .iter()
            .find(|recipe| recipe.kind == kind && recipe.matches_input(stack))
    }
}

/// Parses a Create processing recipe JSON (`create:milling`, ...).
pub(super) fn parse_processing(
    id: &str,
    kind: &str,
    json: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<ProcessingRecipe, String> {
    let kind = ProcessingKind::from_type(kind)
        .ok_or_else(|| format!("unknown Create processing type {kind}"))?;
    let ingredients_json = json
        .get("ingredients")
        .and_then(Value::as_array)
        .ok_or("no ingredients")?;
    let mut ingredients = Vec::with_capacity(ingredients_json.len());
    for entry in ingredients_json {
        ingredients.push(parse_ingredient(entry, tag)?);
    }
    if ingredients.is_empty() {
        return Err("no ingredients".to_owned());
    }
    let processing_time = json
        .get("processing_time")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(100);
    let results_json = json
        .get("results")
        .and_then(Value::as_array)
        .ok_or("no results")?;
    let mut results = Vec::with_capacity(results_json.len());
    for entry in results_json {
        // Fluid results (`fluid`/`amount`) of Create's fluid recipes are not supported yet.
        if entry.get("fluid").is_some() || entry.get("amount").is_some() {
            continue;
        }
        let Some(name) = entry.get("id").and_then(Value::as_str) else {
            continue;
        };
        let item = super::parse::item_id(name)?;
        let count = entry
            .get("count")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or(1);
        #[allow(clippy::cast_possible_truncation, reason = "Java's float cast")]
        let chance = entry.get("chance").and_then(Value::as_f64).unwrap_or(1.0) as f32;
        results.push(ProcessingResult {
            item,
            count,
            chance,
        });
    }
    Ok(ProcessingRecipe {
        id: id.to_owned(),
        kind,
        ingredients,
        processing_time,
        results,
    })
}

/// A Create ingredient: a 1.21.1 ingredient (`item`/`tag`, a list of those) or NeoForge's
/// `neoforge:compound` wrapper around a list of ingredients.
fn parse_ingredient(
    value: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<Ingredient, String> {
    if let Some(object) = value.as_object()
        && object.get("type").and_then(Value::as_str) == Some("neoforge:compound")
    {
        let list = object
            .get("ingredients")
            .ok_or("compound ingredient without ingredients")?;
        return super::parse::ingredient(list, tag);
    }
    super::parse::ingredient(value, tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(kind: &str, json: Value) -> ProcessingRecipe {
        parse_processing("create:test", kind, &json, &|tag| {
            (tag == "minecraft:planks").then(|| {
                let a = soulshale_data::registry::ITEM
                    .id("minecraft:oak_planks")
                    .expect("oak planks");
                let b = soulshale_data::registry::ITEM
                    .id("minecraft:birch_planks")
                    .expect("birch planks");
                vec![a, b]
            })
        })
        .unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn parses_processing_recipes_with_compound_ingredients_and_chances() {
        let recipe = parse(
            "create:milling",
            serde_json::json!({
                "type": "create:milling",
                "ingredients": [{
                    "type": "neoforge:compound",
                    "ingredients": [{"tag": "minecraft:planks"}]
                }],
                "processing_time": 50,
                "results": [
                    {"id": "minecraft:wheat_seeds", "chance": 0.25},
                    {"id": "minecraft:stick", "count": 2}
                ]
            }),
        );
        assert_eq!(recipe.kind, ProcessingKind::Milling);
        assert_eq!(recipe.processing_time, 50);
        assert_eq!(recipe.results.len(), 2);
        assert_eq!(recipe.results[0].chance, 0.25);
        assert_eq!(recipe.results[1].count, 2);
        assert_eq!(recipe.results[1].chance, 1.0);
        let planks = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:birch_planks")
                .expect("birch planks"),
            1,
        );
        assert!(recipe.matches_input(&planks));
        let stone = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:stone")
                .expect("stone"),
            1,
        );
        assert!(!recipe.matches_input(&stone));
        // The default processing time when the file omits it is Create's 100 ticks.
        let pressing = parse(
            "create:pressing",
            serde_json::json!({
                "type": "create:pressing",
                "ingredients": [{"item": "minecraft:iron_ingot"}],
                "results": [{"id": "minecraft:iron_ingot"}]
            }),
        );
        assert_eq!(pressing.kind, ProcessingKind::Pressing);
        assert_eq!(pressing.processing_time, 100);
        // Result counts above one survive `roll_results`.
        let mut random = soulshale_base::random::LegacyRandom::new(7);
        let stacks = pressing.roll_results(&mut random);
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].count, 1);
    }

    #[test]
    fn finds_processing_recipes_in_id_order() {
        let recipes = Recipes {
            create_processing: vec![
                parse(
                    "create:milling",
                    serde_json::json!({
                        "type": "create:milling",
                        "ingredients": [{"item": "minecraft:stone"}],
                        "results": [{"id": "minecraft:cobblestone"}]
                    }),
                ),
                parse(
                    "create:milling",
                    serde_json::json!({
                        "type": "create:milling",
                        "ingredients": [{"item": "minecraft:cobblestone"}],
                        "results": [{"id": "minecraft:gravel"}]
                    }),
                ),
            ],
            ..Recipes::default()
        };
        let stone = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:stone")
                .expect("stone"),
            1,
        );
        let found = recipes
            .find_processing(ProcessingKind::Milling, &stone)
            .expect("milling recipe");
        assert_eq!(found.results[0].item, {
            soulshale_data::registry::ITEM
                .id("minecraft:cobblestone")
                .expect("cobblestone")
        });
        assert!(
            recipes
                .find_processing(ProcessingKind::Crushing, &stone)
                .is_none()
        );
    }
}
