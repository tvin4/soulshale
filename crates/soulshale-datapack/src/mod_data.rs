//! Data pack content shipped inside mod jars: recipe, loot table and tag JSON files.
//!
//! Mod jars (`mods/*.jar`, plus any jars listed in `<server>/mod-packs.json`, e.g. NeoForge's
//! universal jar with the common `c:` tags) carry data pack entries under
//! `data/<namespace>/recipe/**.json`, `data/<namespace>/loot_table/**.json` and
//! `data/<namespace>/tags/item/**.json`. The server loads the recipes whose serializer it
//! understands (the 1.21.1 Vanilla recipe types and Create's processing recipes), adds the
//! modded block loot tables (so breaking a mod block drops its mod items) and merges the item
//! tags with the active data packs' item tags, so modded crafting recipes that use modded
//! items and tags work in the native Rust world.
//!
//! The jar metadata (`META-INF/neoforge.mods.toml`, `fabric.mod.json`, including nested
//! JarJar jars) gives the loaded mod ids, which `neoforge:conditions` are evaluated against
//! (`neoforge:mod_loaded`, `neoforge:not`, `neoforge:tag_empty`, ...).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Most bytes one data file of a mod jar may have.
const MAX_ENTRY_BYTES: u64 = 4 * 1024 * 1024;
/// Most bytes one nested JarJar jar may have.
const MAX_NESTED_JAR_BYTES: u64 = 64 * 1024 * 1024;

/// Recipe, loot table and item tag files read from mod jars.
#[derive(Debug, Default, Clone)]
pub struct ModData {
    /// Recipe id (`<namespace>:<path>`) and recipe file JSON, in jar order.
    pub recipes: Vec<(String, Value)>,
    /// Loot table id (`<namespace>:<path>`, e.g. `create:blocks/cogwheel`) and loot table JSON,
    /// in jar order.
    pub loot_tables: Vec<(String, Value)>,
    /// Item tag id (`<namespace>:<path>`) and tag file JSON.
    pub item_tags: HashMap<String, Value>,
    /// File names of the scanned jars (for logs).
    pub jars: Vec<String>,
    /// Recipes by `type` (all recipes, including serializers the server does not implement).
    pub recipe_types: BTreeMap<String, usize>,
    /// Files of mod jars that could not be read or parsed.
    pub errors: usize,
    /// Mod ids declared by the scanned jars (mods and nested JarJar jars).
    pub loaded_mods: BTreeSet<String>,
}

impl ModData {
    /// Whether no mod jar contributed any data.
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty() && self.loot_tables.is_empty() && self.item_tags.is_empty()
    }

    /// Whether the data pack conditions (`neoforge:conditions`) of a recipe or other data file
    /// are met. `tag` resolves an item tag id (without `#`) to its item ids, for
    /// `neoforge:tag_empty`. Unknown conditions count as not met.
    pub fn conditions_met(&self, json: &Value, tag: &dyn Fn(&str) -> Option<Vec<u16>>) -> bool {
        let Some(list) = json.get("neoforge:conditions").and_then(Value::as_array) else {
            return true;
        };
        list.iter().all(|condition| self.condition(condition, tag))
    }

    fn condition(&self, condition: &Value, tag: &dyn Fn(&str) -> Option<Vec<u16>>) -> bool {
        let Some(kind) = condition.get("type").and_then(Value::as_str) else {
            return false;
        };
        match kind {
            "neoforge:true" => true,
            "neoforge:false" => false,
            "neoforge:mod_loaded" => {
                condition
                    .get("modid")
                    .and_then(Value::as_str)
                    .is_some_and(|modid| {
                        modid == "minecraft"
                            || modid == "neoforge"
                            || self.loaded_mods.contains(modid)
                    })
            }
            "neoforge:not" => condition
                .get("value")
                .is_some_and(|value| !self.condition(value, tag)),
            "neoforge:tag_empty" => {
                condition
                    .get("tag")
                    .and_then(Value::as_str)
                    .is_some_and(|name| {
                        let name = soulshale_data::registry::qualify(name);
                        !tag(name.as_ref()).is_some_and(|items| !items.is_empty())
                    })
            }
            "neoforge:item_exists" => condition
                .get("item")
                .and_then(Value::as_str)
                .is_some_and(|name| soulshale_data::registry::ITEM.id(name).is_some()),
            _ => false,
        }
    }

    /// The mod jars' item tags resolved on top of the base item tags (`tag` -> item ids).
    ///
    /// A mod tag starts from the base pack's tag of the same id (unless `"replace": true`) and
    /// adds its entries; entries of the form `"#other:tag"` pull in the base or mod tag
    /// `other:tag`, and unknown items or tags are skipped (like optional entries). Resolution
    /// repeats until the nested tags stop changing.
    pub fn resolve_item_tags(
        &self,
        base: &dyn Fn(&str) -> Option<Vec<u16>>,
    ) -> HashMap<String, Vec<u16>> {
        let mut raw: Vec<(String, bool, Vec<(String, bool)>)> = Vec::new();
        for (tag, json) in &self.item_tags {
            let replace = json
                .get("replace")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut values = Vec::new();
            for value in json
                .get("values")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match value {
                    Value::String(id) => values.push((id.clone(), true)),
                    Value::Object(object) => {
                        if let Some(id) = object.get("id").and_then(Value::as_str) {
                            let required = object
                                .get("required")
                                .and_then(Value::as_bool)
                                .unwrap_or(true);
                            values.push((id.to_owned(), required));
                        }
                    }
                    _ => {}
                }
            }
            raw.push((tag.clone(), replace, values));
        }
        raw.sort_by(|a, b| a.0.cmp(&b.0));
        let mut resolved: HashMap<String, Vec<u16>> = HashMap::new();
        // Nested tags can appear after their users; repeat until nothing changes.
        for _ in 0..16 {
            let mut changed = false;
            for (tag, replace, values) in &raw {
                let mut items: Vec<u16> = if *replace {
                    Vec::new()
                } else {
                    base(tag).unwrap_or_default()
                };
                for (id, _required) in values {
                    if let Some(nested) = id.strip_prefix('#') {
                        let nested = soulshale_data::registry::qualify(nested);
                        if let Some(list) = resolved.get(nested.as_ref()) {
                            items.extend_from_slice(list);
                        } else if let Some(list) = base(nested.as_ref()) {
                            items.extend_from_slice(&list);
                        }
                    } else if let Some(item) = soulshale_data::registry::ITEM.id(id) {
                        items.push(item);
                    }
                }
                items.sort_unstable();
                items.dedup();
                if resolved.get(tag) != Some(&items) {
                    resolved.insert(tag.clone(), items);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        resolved
    }
}

/// Loads recipe and item tag files from `<server>/mods/*.jar` and from the extra jars listed
/// in `<server>/mod-packs.json` (`{"jars": ["path", ...]}`).
pub fn load(server_dir: &Path) -> ModData {
    let mut data = ModData::default();
    let mut jars: Vec<PathBuf> = Vec::new();
    let mods_dir = server_dir.join("mods");
    if let Ok(entries) = std::fs::read_dir(&mods_dir) {
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("jar"))
            })
            .collect();
        found.sort();
        jars.extend(found);
    }
    let manifest = server_dir.join("mod-packs.json");
    if let Ok(text) = std::fs::read_to_string(&manifest)
        && let Ok(value) = serde_json::from_str::<Value>(&text)
        && let Some(list) = value.get("jars").and_then(Value::as_array)
    {
        for path in list.iter().filter_map(Value::as_str) {
            let path = PathBuf::from(path);
            if path.is_file() && !jars.contains(&path) {
                jars.push(path);
            }
        }
    }
    for jar in jars {
        match scan_jar(&jar, &mut data) {
            Ok(()) => data.jars.push(
                jar.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
            Err(e) => {
                data.errors = data.errors.saturating_add(1);
                log::warn!("mod jar {}: {e}", jar.display());
            }
        }
    }
    data
}

fn scan_jar(path: &Path, data: &mut ModData) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let label = path.display().to_string();
    scan_archive(&mut zip, &label, data, 1);
    Ok(())
}

/// Scans one jar archive: data pack files, mod metadata and (up to `depth` levels) nested
/// JarJar jars.
fn scan_archive<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    label: &str,
    data: &mut ModData,
    depth: u32,
) {
    for index in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(index) else {
            continue;
        };
        let size = entry.size();
        if size > MAX_ENTRY_BYTES && !(depth > 1 && size <= MAX_NESTED_JAR_BYTES) {
            continue;
        }
        let Ok(name) = entry.name().map(std::borrow::Cow::into_owned) else {
            continue;
        };
        // Mod metadata (mod ids for `neoforge:mod_loaded`).
        if name == "META-INF/neoforge.mods.toml" || name == "fabric.mod.json" {
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                collect_mod_metadata(&name, &text, &mut data.loaded_mods);
            }
            continue;
        }
        // Nested JarJar jars: metadata (and data files) of flywheel, ponder, ...
        if depth > 1
            && size <= MAX_NESTED_JAR_BYTES
            && name.starts_with("META-INF/jarjar/")
            && name.ends_with(".jar")
        {
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_ok()
                && let Ok(mut nested) = zip::ZipArchive::new(Cursor::new(bytes))
            {
                scan_archive(&mut nested, &format!("{label}!{name}"), data, depth - 1);
            }
            continue;
        }
        let Some(rest) = name.strip_prefix("data/") else {
            continue;
        };
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 3 {
            continue;
        }
        let namespace = parts[0];
        if namespace.is_empty() {
            continue;
        }
        #[derive(Clone, Copy)]
        enum DataFile {
            Recipe,
            LootTable,
            ItemTag,
        }
        let (key, kind) = if parts[1] == "recipe" {
            // The Vanilla pack already provides the `minecraft:` recipes; a mod jar's copies
            // of them (NeoForge's universal jar carries the Vanilla recipe files) would only
            // duplicate the pack's recipes.
            if namespace == "minecraft" {
                continue;
            }
            let Some(path) = parts[2..]
                .join("/")
                .strip_suffix(".json")
                .map(str::to_owned)
            else {
                continue;
            };
            (format!("{namespace}:{path}"), DataFile::Recipe)
        } else if parts[1] == "loot_table" {
            // The Vanilla pack provides the `minecraft:` loot tables as well.
            if namespace == "minecraft" {
                continue;
            }
            let Some(path) = parts[2..]
                .join("/")
                .strip_suffix(".json")
                .map(str::to_owned)
            else {
                continue;
            };
            (format!("{namespace}:{path}"), DataFile::LootTable)
        } else if parts[1] == "tags" && parts.len() >= 4 && parts[2] == "item" {
            let Some(path) = parts[3..]
                .join("/")
                .strip_suffix(".json")
                .map(str::to_owned)
            else {
                continue;
            };
            (format!("{namespace}:{path}"), DataFile::ItemTag)
        } else {
            continue;
        };
        let mut text = String::new();
        if let Err(e) = entry.read_to_string(&mut text) {
            log::warn!("mod jar {label}: {name}: {e}");
            data.errors = data.errors.saturating_add(1);
            continue;
        }
        let json: Value = match serde_json::from_str(&text) {
            Ok(json) => json,
            Err(e) => {
                log::warn!("mod jar {label}: {name}: {e}");
                data.errors = data.errors.saturating_add(1);
                continue;
            }
        };
        match kind {
            DataFile::Recipe => {
                let kind = json
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                *data.recipe_types.entry(kind).or_insert(0) += 1;
                data.recipes.push((key, json));
            }
            DataFile::LootTable => data.loot_tables.push((key, json)),
            DataFile::ItemTag => {
                data.item_tags.insert(key, json);
            }
        }
    }
}

/// Collects the declared mod ids of `META-INF/neoforge.mods.toml` (the `modId` entries of each
/// `[[mods]]` section, not the dependency entries) or `fabric.mod.json` (`"id"`).
fn collect_mod_metadata(name: &str, text: &str, mods: &mut BTreeSet<String>) {
    if name == "META-INF/neoforge.mods.toml" {
        let mut in_mods = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("[[") {
                in_mods = line == "[[mods]]";
            } else if in_mods && line.starts_with("modId") {
                if let Some((_, value)) = line.split_once('=')
                    && let Some(id) = value.trim().strip_prefix('"')
                    && let Some(id) = id.strip_suffix('"')
                    && !id.is_empty()
                {
                    mods.insert(id.to_owned());
                }
            }
        }
    } else if name == "fabric.mod.json"
        && let Ok(json) = serde_json::from_str::<Value>(text)
        && let Some(id) = json.get("id").and_then(Value::as_str)
    {
        mods.insert(id.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nested_and_extended_mod_tags() {
        let mut data = ModData::default();
        data.item_tags.insert(
            "c:ingots".to_owned(),
            serde_json::json!({"values": ["#c:ingots/iron", "minecraft:copper_ingot"]}),
        );
        data.item_tags.insert(
            "c:ingots/iron".to_owned(),
            serde_json::json!({"values": ["minecraft:iron_ingot", {"id": "modtest:missing", "required": false}]}),
        );
        data.item_tags.insert(
            "minecraft:planks".to_owned(),
            serde_json::json!({"values": ["minecraft:oak_planks"]}),
        );
        let base =
            |tag: &str| -> Option<Vec<u16>> { (tag == "minecraft:planks").then(|| vec![1, 2]) };
        let resolved = data.resolve_item_tags(&base);
        let planks = soulshale_data::registry::ITEM
            .id("minecraft:oak_planks")
            .expect("oak planks");
        let mut planks_items = vec![1, 2, planks];
        planks_items.sort_unstable();
        assert_eq!(resolved["minecraft:planks"], planks_items);
        let mut ingots = vec![
            soulshale_data::registry::ITEM
                .id("minecraft:iron_ingot")
                .expect("iron ingot"),
            soulshale_data::registry::ITEM
                .id("minecraft:copper_ingot")
                .expect("copper ingot"),
        ];
        ingots.sort_unstable();
        assert_eq!(resolved["c:ingots"], ingots);
    }

    #[test]
    fn evaluates_neoforge_conditions() {
        let mut data = ModData::default();
        data.loaded_mods.insert("create".to_owned());
        let no_tags = |_tag: &str| None;
        let condition = |json: Value| -> bool {
            data.conditions_met(
                &serde_json::json!({"neoforge:conditions": [json]}),
                &no_tags,
            )
        };
        assert!(condition(
            serde_json::json!({"type": "neoforge:mod_loaded", "modid": "create"})
        ));
        assert!(condition(
            serde_json::json!({"type": "neoforge:mod_loaded", "modid": "minecraft"})
        ));
        assert!(!condition(
            serde_json::json!({"type": "neoforge:mod_loaded", "modid": "ae2"})
        ));
        assert!(condition(serde_json::json!({
            "type": "neoforge:not",
            "value": {"type": "neoforge:mod_loaded", "modid": "ae2"}
        })));
        let empty_tag = serde_json::json!({"type": "neoforge:tag_empty", "tag": "c:gems"});
        assert!(no_tags("c:gems").is_none());
        assert!(condition(empty_tag));
        let with_tag = |tag: &str| -> Option<Vec<u16>> { (tag == "c:gems").then(|| vec![1, 2]) };
        assert!(!data.conditions_met(
            &serde_json::json!({"neoforge:conditions": [
                {"type": "neoforge:tag_empty", "tag": "c:gems"}
            ]}),
            &with_tag
        ));
        assert!(!condition(
            serde_json::json!({"type": "neoforge:mod_loaded"})
        ));
    }

    #[test]
    fn reads_top_level_and_nested_recipe_and_tag_paths() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("soulshale-mod-data-{}.jar", std::process::id()));
        {
            let file = std::fs::File::create(&path).expect("temp jar");
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            let mut write = |name: &str, body: &str| {
                use std::io::Write;
                zip.start_file(name, options).expect("zip entry");
                zip.write_all(body.as_bytes()).expect("zip body");
            };
            write(
                "META-INF/neoforge.mods.toml",
                "[[mods]]\nmodId=\"modtest\"\n[[dependencies.modtest]]\nmodId=\"neoforge\"\n",
            );
            write(
                "data/modtest/recipe/top.json",
                r#"{"type":"minecraft:crafting_shapeless","ingredients":[],"result":{"id":"minecraft:stone"}}"#,
            );
            write(
                "data/modtest/recipe/nested/inner.json",
                r#"{"type":"create:milling","ingredients":[],"result":{"id":"minecraft:stone"}}"#,
            );
            write(
                "data/modtest/tags/item/group/tag.json",
                r#"{"values":["minecraft:stone"]}"#,
            );
            write(
                "data/modtest/loot_table/blocks/example_block.json",
                r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"modtest:example_item"}]}]}"#,
            );
            write(
                "data/modtest/loot_table/chests/nested/loot.json",
                r#"{"type":"minecraft:chest","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:stone"}]}]}"#,
            );
            write(
                "data/minecraft/loot_table/blocks/stone.json",
                r#"{"type":"minecraft:block","pools":[]}"#,
            );
            zip.finish().expect("zip finish");
        }
        let mut data = ModData::default();
        scan_jar(&path, &mut data).expect("scan");
        let _ = std::fs::remove_file(&path);
        let ids: Vec<&str> = data.recipes.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, vec!["modtest:top", "modtest:nested/inner"]);
        assert_eq!(data.recipe_types["minecraft:crafting_shapeless"], 1);
        assert_eq!(data.recipe_types["create:milling"], 1);
        let loot: Vec<&str> = data.loot_tables.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            loot,
            vec!["modtest:blocks/example_block", "modtest:chests/nested/loot"]
        );
        assert!(data.item_tags.contains_key("modtest:group/tag"));
        assert!(data.loaded_mods.contains("modtest"));
        assert!(!data.loaded_mods.contains("neoforge"));
    }
}
