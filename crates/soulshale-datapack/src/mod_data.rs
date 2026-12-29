//! Data pack content shipped inside mod jars: recipe JSON files and item tags.
//!
//! Mod jars (`mods/*.jar`, plus any jars listed in `<server>/mod-packs.json`, e.g. NeoForge's
//! universal jar with the common `c:` tags) carry data pack entries under
//! `data/<namespace>/recipe/**.json` and `data/<namespace>/tags/item/**.json`. The server loads
//! the recipes whose serializer it understands (the 1.21.1 Vanilla recipe types) and merges the
//! item tags with the active data packs' item tags, so modded crafting recipes that use modded
//! items and tags work in the native Rust world.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Most bytes one data file of a mod jar may have.
const MAX_ENTRY_BYTES: u64 = 4 * 1024 * 1024;

/// Recipe and item tag files read from mod jars.
#[derive(Debug, Default, Clone)]
pub struct ModData {
    /// Recipe id (`<namespace>:<path>`) and recipe file JSON, in jar order.
    pub recipes: Vec<(String, Value)>,
    /// Item tag id (`<namespace>:<path>`) and tag file JSON.
    pub item_tags: HashMap<String, Value>,
    /// File names of the scanned jars (for logs).
    pub jars: Vec<String>,
    /// Recipes by `type` (all recipes, including serializers the server does not implement).
    pub recipe_types: BTreeMap<String, usize>,
    /// Files of mod jars that could not be read or parsed.
    pub errors: usize,
}

impl ModData {
    /// Whether no mod jar contributed any data.
    pub fn is_empty(&self) -> bool {
        self.recipes.is_empty() && self.item_tags.is_empty()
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
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        if entry.size() > MAX_ENTRY_BYTES {
            continue;
        }
        let Ok(name) = entry.name().map(std::borrow::Cow::into_owned) else {
            continue;
        };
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
        let (key, is_recipe) = if parts[1] == "recipe" {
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
            (format!("{namespace}:{path}"), true)
        } else if parts[1] == "tags" && parts.len() >= 4 && parts[2] == "item" {
            let Some(path) = parts[3..]
                .join("/")
                .strip_suffix(".json")
                .map(str::to_owned)
            else {
                continue;
            };
            (format!("{namespace}:{path}"), false)
        } else {
            continue;
        };
        let mut text = String::new();
        if let Err(e) = entry.read_to_string(&mut text) {
            log::warn!("mod jar {}: {name}: {e}", path.display());
            data.errors = data.errors.saturating_add(1);
            continue;
        }
        let json: Value = match serde_json::from_str(&text) {
            Ok(json) => json,
            Err(e) => {
                log::warn!("mod jar {}: {name}: {e}", path.display());
                data.errors = data.errors.saturating_add(1);
                continue;
            }
        };
        if is_recipe {
            let kind = json
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            *data.recipe_types.entry(kind).or_insert(0) += 1;
            data.recipes.push((key, json));
        } else {
            data.item_tags.insert(key, json);
        }
    }
    Ok(())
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
            zip.finish().expect("zip finish");
        }
        let mut data = ModData::default();
        scan_jar(&path, &mut data).expect("scan");
        let _ = std::fs::remove_file(&path);
        let ids: Vec<&str> = data.recipes.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, vec!["modtest:top", "modtest:nested/inner"]);
        assert_eq!(data.recipe_types["minecraft:crafting_shapeless"], 1);
        assert_eq!(data.recipe_types["create:milling"], 1);
        assert!(data.item_tags.contains_key("modtest:group/tag"));
    }
}
