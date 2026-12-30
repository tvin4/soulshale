//! Create's processing recipes (`create:milling`, `create:crushing`, `create:pressing`,
//! `create:compacting`, `create:mixing`, `create:deploying`, `create:haunting`,
//! `create:splashing`, `create:cutting`, `create:item_application`), read from the recipe files
//! of mod jars. Their JSON is Create's `ProcessingRecipe`: an `ingredients` list, a
//! `processing_time` in ticks
//! (default 100), an optional `heat_requirement` (`heated`/`superheated`, none by default), an
//! optional `keep_held_item` (deploying: the held tool is not consumed) and a `results` list
//! with a count and a chance per output.
//!
//! Ingredients are 1.21.1 ingredients (`{"item": ...}`, `{"tag": ...}` or a list of those),
//! NeoForge's `neoforge:compound` wrapper around a list of such entries, and fluid ingredients
//! (`neoforge:single` / `neoforge:tag` with a `fluid`/`amount`), which are recorded as
//! [`ProcessingRecipe::has_fluid`] because the native server does not simulate fluids yet.
//! Multi-ingredient recipes (`create:compacting`) match against a list of stacks with
//! [`ProcessingRecipe::match_inputs`].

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
    Compacting,
    Mixing,
    Deploying,
    Haunting,
    Splashing,
    Cutting,
    ItemApplication,
}

impl ProcessingKind {
    /// The kind of a Create recipe `type` (`create:milling`, ...), `None` for the other Create
    /// serializers.
    pub fn from_type(kind: &str) -> Option<Self> {
        match kind {
            "create:milling" => Some(Self::Milling),
            "create:crushing" => Some(Self::Crushing),
            "create:pressing" => Some(Self::Pressing),
            "create:compacting" => Some(Self::Compacting),
            "create:mixing" => Some(Self::Mixing),
            "create:deploying" => Some(Self::Deploying),
            "create:haunting" => Some(Self::Haunting),
            "create:splashing" => Some(Self::Splashing),
            "create:cutting" => Some(Self::Cutting),
            "create:item_application" => Some(Self::ItemApplication),
            _ => None,
        }
    }

    /// The recipe `type` name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Milling => "create:milling",
            Self::Crushing => "create:crushing",
            Self::Pressing => "create:pressing",
            Self::Compacting => "create:compacting",
            Self::Mixing => "create:mixing",
            Self::Deploying => "create:deploying",
            Self::Haunting => "create:haunting",
            Self::Splashing => "create:splashing",
            Self::Cutting => "create:cutting",
            Self::ItemApplication => "create:item_application",
        }
    }
}

/// `HeatCondition` of a Create processing recipe: `heat_requirement` in the JSON, `None` when
/// omitted. Basin recipes are matched with the [`HeatLevel`] of a blaze burner below the basin
/// (`Recipes::find_processing_inputs_with_heat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HeatRequirement {
    #[default]
    None,
    Heated,
    Superheated,
}

/// `BlazeBurnerBlock.HeatLevel`: the heat a blaze burner provides, ordered as Create's enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum HeatLevel {
    #[default]
    None,
    Smouldering,
    Fading,
    Kindled,
    Seething,
}

impl HeatLevel {
    /// `HeatCondition.testBlazeBurner`: `heated` needs at least `fading` (anything but `none`
    /// and `smouldering`), `superheated` needs `seething`, and no requirement always passes.
    pub fn satisfies(self, requirement: HeatRequirement) -> bool {
        match requirement {
            HeatRequirement::None => true,
            HeatRequirement::Heated => self >= Self::Fading,
            HeatRequirement::Superheated => self == Self::Seething,
        }
    }
}

impl HeatRequirement {
    fn from_name(name: &str) -> Self {
        match name {
            "heated" => Self::Heated,
            "superheated" => Self::Superheated,
            _ => Self::None,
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
    /// The input ingredients: one stack for the standard processing recipes, one item per
    /// ingredient for multi-ingredient ones (`create:compacting`).
    pub ingredients: Vec<Ingredient>,
    /// Whether the recipe declares a fluid ingredient (recorded, not consumed: the native
    /// server has no fluid handling for Create machines yet, so such recipes never match).
    pub has_fluid: bool,
    /// `heat_requirement` (`heated`/`superheated`); [`HeatRequirement::None`] when omitted.
    pub heat: HeatRequirement,
    /// `keep_held_item` (deploying recipes): the deployed tool/held stack is not consumed.
    pub keep_held: bool,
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

    /// Matches the recipe's item ingredients against `stacks` (a basin's input inventory):
    /// each ingredient consumes one item from a distinct matching stack slot (a slot with a
    /// larger count can supply several identical ingredients). Returns the slot index for
    /// each ingredient in recipe order; recipes with fluid ingredients never match.
    pub fn match_inputs(&self, stacks: &[ItemStack]) -> Option<Vec<usize>> {
        if self.has_fluid || self.ingredients.is_empty() {
            return None;
        }
        let mut counts: Vec<i32> = stacks
            .iter()
            .map(|stack| if stack.is_empty() { 0 } else { stack.count })
            .collect();
        let mut used = Vec::with_capacity(self.ingredients.len());
        for ingredient in &self.ingredients {
            let slot = (0..stacks.len())
                .find(|&index| counts[index] > 0 && ingredient.test(&stacks[index]))?;
            counts[slot] -= 1;
            used.push(slot);
        }
        Some(used)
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

    /// The first `create:deploying` recipe matching the held tool (second ingredient) deployed
    /// onto `target` (first ingredient), in id order (`DeployerBlockEntity.getRecipe`).
    pub fn find_deploying(
        &self,
        target: &ItemStack,
        held: &ItemStack,
    ) -> Option<&ProcessingRecipe> {
        if target.is_empty() || held.is_empty() {
            return None;
        }
        self.create_processing.iter().find(|recipe| {
            recipe.kind == ProcessingKind::Deploying
                && !recipe.has_fluid
                && recipe.ingredients.len() == 2
                && recipe.ingredients[0].test(target)
                && recipe.ingredients[1].test(held)
        })
    }

    /// The first `create:item_application` recipe whose first ingredient matches the item of
    /// the placed block `state` (`ItemApplicationRecipe.testBlock`) and whose second ingredient
    /// matches `held`, in id order (`ManualApplicationRecipe.manualApplicationRecipesApplyInWorld`).
    pub fn find_item_application(
        &self,
        state: soulshale_data::block::BlockState,
        held: &ItemStack,
    ) -> Option<&ProcessingRecipe> {
        if held.is_empty() || state.is_air() {
            return None;
        }
        let block = state.block();
        let info = block.info();
        let item = if info.item != u16::MAX {
            info.item
        } else {
            let item = soulshale_data::item::ItemId::by_name(block.name())?;
            if item.block() != Some(block) {
                return None;
            }
            item.0
        };
        self.find_item_application_item(&ItemStack::new(item, 1), held)
    }

    /// The first `create:item_application` recipe matching the item stack `target` (an item on
    /// a depot or belt) and the held item `held` (Create converts item application recipes to
    /// deployer recipes: `ManualApplicationRecipe.asDeploying`).
    pub fn find_item_application_item(
        &self,
        target: &ItemStack,
        held: &ItemStack,
    ) -> Option<&ProcessingRecipe> {
        if target.is_empty() || held.is_empty() {
            return None;
        }
        self.create_processing.iter().find(|recipe| {
            recipe.kind == ProcessingKind::ItemApplication
                && !recipe.has_fluid
                && recipe.ingredients.len() == 2
                && recipe.ingredients[0].test(target)
                && recipe.ingredients[1].test(held)
        })
    }

    /// The first multi-ingredient Create processing recipe of `kind` matching the items of
    /// `stacks` (a basin inventory), with the slots it consumes, in id order, ignoring recipes
    /// that require heat (no heat source; [`Self::find_processing_inputs_with_heat`]).
    pub fn find_processing_inputs(
        &self,
        kind: ProcessingKind,
        stacks: &[ItemStack],
    ) -> Option<(ProcessingRecipe, Vec<usize>)> {
        self.find_processing_inputs_with_heat(kind, stacks, HeatLevel::None)
    }

    /// The first multi-ingredient Create processing recipe of `kind` matching the items of
    /// `stacks` (a basin inventory) with the blaze burner `heat` below the basin, with the
    /// slots it consumes, in id order. Recipes with fluid ingredients or fluid-only recipes are
    /// skipped; recipes requiring heat match when `heat.satisfies(recipe.heat)`.
    pub fn find_processing_inputs_with_heat(
        &self,
        kind: ProcessingKind,
        stacks: &[ItemStack],
        heat: HeatLevel,
    ) -> Option<(ProcessingRecipe, Vec<usize>)> {
        self.create_processing.iter().find_map(|recipe| {
            (recipe.kind == kind && heat.satisfies(recipe.heat))
                .then(|| {
                    recipe
                        .match_inputs(stacks)
                        .map(|used| (recipe.clone(), used))
                })
                .flatten()
        })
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
    let mut has_fluid = false;
    for entry in ingredients_json {
        // Fluid ingredients (`neoforge:single` / `neoforge:tag` with `fluid`/`amount`) are not
        // supported yet; the recipe is still loaded but can never match.
        if is_fluid_ingredient(entry) {
            has_fluid = true;
            continue;
        }
        ingredients.push(parse_ingredient(entry, tag)?);
    }
    if ingredients.is_empty() && !has_fluid {
        return Err("no ingredients".to_owned());
    }
    let heat = json
        .get("heat_requirement")
        .and_then(Value::as_str)
        .map_or(HeatRequirement::None, HeatRequirement::from_name);
    let keep_held = json
        .get("keep_held_item")
        .and_then(Value::as_bool)
        .unwrap_or(false);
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
        has_fluid,
        heat,
        keep_held,
        processing_time,
        results,
    })
}

/// Whether an ingredient JSON entry is a fluid ingredient of a Create processing recipe:
/// NeoForge's `neoforge:single`/`neoforge:tag` fluid ingredients carry `fluid` or `amount`.
fn is_fluid_ingredient(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    object.get("fluid").is_some()
        || (object.get("type").and_then(Value::as_str) == Some("neoforge:tag")
            && object.get("amount").is_some())
}

/// A Create ingredient: a 1.21.1 ingredient (`item`/`tag`, a list of those) or NeoForge's
/// `neoforge:compound` wrapper around a list of ingredients.
fn parse_ingredient(
    value: &Value,
    tag: &dyn Fn(&str) -> Option<Vec<u16>>,
) -> Result<Ingredient, String> {
    if let Some(object) = value.as_object() {
        let kind = object.get("type").and_then(Value::as_str);
        if kind == Some("neoforge:compound") {
            let list = object
                .get("ingredients")
                .ok_or("compound ingredient without ingredients")?;
            return super::parse::ingredient(list, tag);
        }
        // NeoForge's block-tag ingredient (`neoforge:block_tag`, e.g. `minecraft:convertable_to_mud`):
        // resolved like the item tag of the same name when one exists, empty otherwise (such
        // recipes carry fluid ingredients in Create's data and never match natively anyway).
        if kind == Some("neoforge:block_tag") {
            let tag_name = object
                .get("tag")
                .and_then(Value::as_str)
                .ok_or("block_tag ingredient without tag")?;
            let mut entry = serde_json::Map::new();
            entry.insert("tag".to_owned(), Value::String(tag_name.to_owned()));
            return Ok(super::parse::ingredient(&Value::Object(entry), tag).unwrap_or_default());
        }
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

    #[test]
    fn parses_compacting_recipes_with_fluid_ingredients_flagged() {
        let ice = parse(
            "create:compacting",
            serde_json::json!({
                "type": "create:compacting",
                "ingredients": [
                    {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                    {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                    {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                    {"item": "minecraft:snow_block"}, {"item": "minecraft:snow_block"},
                    {"item": "minecraft:snow_block"}
                ],
                "results": [{"id": "minecraft:ice"}]
            }),
        );
        assert_eq!(ice.kind, ProcessingKind::Compacting);
        assert!(!ice.has_fluid);
        assert_eq!(ice.ingredients.len(), 9);
        let snow = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:snow_block")
                .expect("snow block"),
            4,
        );
        // 8 snow blocks are not enough for the nine ingredients; the greedy matcher drains
        // slot 0 first, then slot 1, and reports no match.
        let mut stacks = vec![snow.clone(), snow, ItemStack::EMPTY];
        assert_eq!(ice.match_inputs(&stacks), None);
        stacks.push(ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:snow_block")
                .expect("snow block"),
            1,
        ));
        let used = ice.match_inputs(&stacks).expect("9 snow blocks");
        // Slots 0 and 1 (four snow blocks each) drain first; the ninth block comes from slot 3.
        assert_eq!(used, vec![0, 0, 0, 0, 1, 1, 1, 1, 3]);

        let andesite = parse(
            "create:compacting",
            serde_json::json!({
                "type": "create:compacting",
                "ingredients": [
                    {"item": "minecraft:flint"},
                    {"item": "minecraft:gravel"},
                    {"type": "neoforge:single", "amount": 100, "fluid": "minecraft:lava"}
                ],
                "results": [{"id": "minecraft:andesite"}]
            }),
        );
        assert!(andesite.has_fluid);
        assert_eq!(andesite.ingredients.len(), 2);
        // Fluid recipes never match until fluids are simulated.
        let flint = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:flint")
                .expect("flint"),
            1,
        );
        let gravel = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:gravel")
                .expect("gravel"),
            1,
        );
        assert_eq!(
            andesite.match_inputs(&[flint.clone(), gravel.clone()]),
            None
        );
        assert!(!andesite.matches_input(&flint));

        let fluid_only = parse(
            "create:compacting",
            serde_json::json!({
                "type": "create:compacting",
                "ingredients": [
                    {"type": "neoforge:tag", "amount": 1000, "tag": "c:honey"}
                ],
                "results": [{"id": "minecraft:honey_block"}]
            }),
        );
        assert!(fluid_only.has_fluid);
        assert!(fluid_only.ingredients.is_empty());
        assert_eq!(fluid_only.match_inputs(&[gravel]), None);
    }

    #[test]
    fn parses_mixing_recipes_with_heat_and_block_tag_ingredients() {
        let alloy = parse(
            "create:mixing",
            serde_json::json!({
                "type": "create:mixing",
                "ingredients": [
                    {"item": "minecraft:andesite"},
                    {"item": "minecraft:iron_nugget"}
                ],
                "results": [{"id": "minecraft:diorite"}]
            }),
        );
        assert_eq!(alloy.kind, ProcessingKind::Mixing);
        assert_eq!(alloy.heat, HeatRequirement::None);
        assert_eq!(alloy.processing_time, 100);
        let brass = parse(
            "create:mixing",
            serde_json::json!({
                "type": "create:mixing",
                "heat_requirement": "heated",
                "ingredients": [
                    {"item": "minecraft:copper_ingot"},
                    {"item": "minecraft:gold_ingot"}
                ],
                "results": [{"id": "minecraft:gold_ingot", "count": 2}]
            }),
        );
        assert_eq!(brass.heat, HeatRequirement::Heated);
        // `neoforge:block_tag` ingredients parse (an absent item tag becomes an empty
        // ingredient); the recipe here also declares a fluid ingredient, so it never matches.
        let mud = parse(
            "create:mixing",
            serde_json::json!({
                "type": "create:mixing",
                "ingredients": [
                    {"type": "neoforge:block_tag", "tag": "minecraft:convertable_to_mud"},
                    {"type": "neoforge:single", "amount": 250, "fluid": "minecraft:water"}
                ],
                "results": [{"id": "minecraft:mud"}]
            }),
        );
        assert!(mud.has_fluid);
        assert_eq!(mud.ingredients.len(), 1);
        assert!(mud.ingredients[0].is_empty());

        let stack = |name: &str| {
            ItemStack::new(
                soulshale_data::registry::ITEM
                    .id(name)
                    .unwrap_or_else(|| panic!("{name}")),
                1,
            )
        };
        let alloy_inputs = [stack("minecraft:andesite"), stack("minecraft:iron_nugget")];
        assert_eq!(
            alloy.match_inputs(&alloy_inputs),
            Some(vec![0, 1]),
            "andesite alloy matches andesite + iron nugget"
        );
        let brass_inputs = [
            stack("minecraft:copper_ingot"),
            stack("minecraft:gold_ingot"),
        ];
        assert_eq!(brass.match_inputs(&brass_inputs), Some(vec![0, 1]));
        let recipes = Recipes {
            create_processing: vec![brass.clone(), alloy.clone()],
            ..Recipes::default()
        };
        // Recipes requiring heat are skipped by basin matching; the item-only recipe matches.
        assert!(
            recipes
                .find_processing_inputs(ProcessingKind::Mixing, &brass_inputs)
                .is_none()
        );
        let (found, used) = recipes
            .find_processing_inputs(ProcessingKind::Mixing, &alloy_inputs)
            .expect("mixing recipe");
        assert_eq!(found.id, alloy.id);
        assert_eq!(used, vec![0, 1]);
    }

    #[test]
    fn parses_deploying_recipes_with_keep_held_item() {
        let consume = parse(
            "create:deploying",
            serde_json::json!({
                "type": "create:deploying",
                "ingredients": [
                    {"item": "minecraft:stone"},
                    {"item": "minecraft:oak_planks"}
                ],
                "results": [{"id": "minecraft:stone_bricks"}]
            }),
        );
        assert_eq!(consume.kind, ProcessingKind::Deploying);
        assert!(!consume.keep_held);
        assert_eq!(consume.ingredients.len(), 2);
        let keep = parse(
            "create:deploying",
            serde_json::json!({
                "type": "create:deploying",
                "keep_held_item": true,
                "ingredients": [
                    {"item": "minecraft:copper_block"},
                    {"tag": "minecraft:planks"}
                ],
                "results": [{"id": "minecraft:cut_copper"}]
            }),
        );
        assert_eq!(keep.kind, ProcessingKind::Deploying);
        assert!(keep.keep_held);
        let stack = |name: &str| {
            ItemStack::new(
                soulshale_data::registry::ITEM
                    .id(name)
                    .unwrap_or_else(|| panic!("{name}")),
                1,
            )
        };
        let recipes = Recipes {
            create_processing: vec![consume.clone(), keep.clone()],
            ..Recipes::default()
        };
        let stone = stack("minecraft:stone");
        let copper = stack("minecraft:copper_block");
        let oak_planks = stack("minecraft:oak_planks");
        let birch_planks = stack("minecraft:birch_planks");
        let found = recipes
            .find_deploying(&stone, &oak_planks)
            .expect("consume recipe");
        assert_eq!(found.id, consume.id);
        assert!(
            recipes.find_deploying(&stone, &birch_planks).is_none(),
            "item ingredient must not match another plank"
        );
        let found = recipes
            .find_deploying(&copper, &birch_planks)
            .expect("keep-held tag recipe");
        assert_eq!(found.id, keep.id);
        assert!(found.keep_held);
        assert!(
            recipes
                .find_deploying(&stack("minecraft:dirt"), &oak_planks)
                .is_none()
        );
    }

    #[test]
    fn parses_item_application_recipes_and_matches_block_items() {
        let recipe = parse(
            "create:item_application",
            serde_json::json!({
                "type": "create:item_application",
                "ingredients": [
                    {"tag": "minecraft:planks"},
                    {"item": "minecraft:copper_ingot"}
                ],
                "results": [{"id": "minecraft:cut_copper"}]
            }),
        );
        assert_eq!(recipe.kind, ProcessingKind::ItemApplication);
        assert_eq!(recipe.ingredients.len(), 2);
        assert_eq!(recipe.results.len(), 1);
        let recipes = Recipes {
            create_processing: vec![recipe.clone()],
            ..Recipes::default()
        };
        let planks_block = soulshale_data::block::BlockId::by_name("minecraft:oak_planks")
            .expect("oak planks block")
            .default_state();
        let copper = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:copper_ingot")
                .expect("copper ingot"),
            1,
        );
        let found = recipes
            .find_item_application(planks_block, &copper)
            .expect("item application recipe");
        assert_eq!(found.id, recipe.id);
        let stone = soulshale_data::block::BlockId::by_name("minecraft:stone")
            .expect("stone")
            .default_state();
        assert!(recipes.find_item_application(stone, &copper).is_none());
        let stick = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:stick")
                .expect("stick"),
            1,
        );
        assert!(
            recipes
                .find_item_application(planks_block, &stick)
                .is_none()
        );
        // Item stack form (deployer on a depot or belt: `ManualApplicationRecipe.asDeploying`).
        let planks = ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:birch_planks")
                .expect("birch planks"),
            1,
        );
        assert!(
            recipes
                .find_item_application_item(&planks, &copper)
                .is_some()
        );
        assert!(
            recipes
                .find_item_application_item(&stone_item(), &copper)
                .is_none()
        );
    }

    fn stone_item() -> ItemStack {
        ItemStack::new(
            soulshale_data::registry::ITEM
                .id("minecraft:stone")
                .expect("stone"),
            1,
        )
    }

    #[test]
    fn heat_requirement_matches_only_with_enough_blaze_burner_heat() {
        let heated = parse(
            "create:mixing",
            serde_json::json!({
                "type": "create:mixing",
                "heat_requirement": "heated",
                "ingredients": [
                    {"item": "minecraft:copper_ingot"},
                    {"item": "minecraft:gold_ingot"}
                ],
                "results": [{"id": "minecraft:gold_ingot", "count": 2}]
            }),
        );
        let superheated = parse(
            "create:mixing",
            serde_json::json!({
                "type": "create:mixing",
                "heat_requirement": "superheated",
                "ingredients": [{"item": "minecraft:cobblestone"}],
                "results": [{"id": "minecraft:stone"}]
            }),
        );
        let recipes = Recipes {
            create_processing: vec![heated.clone(), superheated.clone()],
            ..Recipes::default()
        };
        let item = |name: &str| {
            ItemStack::new(
                soulshale_data::registry::ITEM
                    .id(name)
                    .unwrap_or_else(|| panic!("{name}")),
                1,
            )
        };
        let heated_inputs = [item("minecraft:copper_ingot"), item("minecraft:gold_ingot")];
        assert!(
            recipes
                .find_processing_inputs(ProcessingKind::Mixing, &heated_inputs)
                .is_none(),
            "no heat source: heated recipes are skipped"
        );
        assert!(
            recipes
                .find_processing_inputs_with_heat(
                    ProcessingKind::Mixing,
                    &heated_inputs,
                    HeatLevel::Smouldering
                )
                .is_none()
        );
        for heat in [HeatLevel::Fading, HeatLevel::Kindled, HeatLevel::Seething] {
            let (found, used) = recipes
                .find_processing_inputs_with_heat(ProcessingKind::Mixing, &heated_inputs, heat)
                .unwrap_or_else(|| panic!("heated recipe with {heat:?}"));
            assert_eq!(found.id, heated.id);
            assert_eq!(used, vec![0, 1]);
        }
        let cobble = [item("minecraft:cobblestone")];
        assert!(
            recipes
                .find_processing_inputs_with_heat(
                    ProcessingKind::Mixing,
                    &cobble,
                    HeatLevel::Kindled
                )
                .is_none(),
            "superheated needs seething"
        );
        let (found, _) = recipes
            .find_processing_inputs_with_heat(ProcessingKind::Mixing, &cobble, HeatLevel::Seething)
            .expect("superheated with seething");
        assert_eq!(found.id, superheated.id);
        assert!(HeatLevel::None.satisfies(HeatRequirement::None));
        assert!(!HeatLevel::None.satisfies(HeatRequirement::Heated));
        assert!(HeatLevel::Fading.satisfies(HeatRequirement::Heated));
        assert!(!HeatLevel::Fading.satisfies(HeatRequirement::Superheated));
        assert!(HeatLevel::Seething.satisfies(HeatRequirement::Superheated));
    }
}
