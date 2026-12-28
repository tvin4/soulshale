//! Reads the snapshots written by the Soulshale companion mod running inside the official
//! NeoForge backend (`java/neoforge-bridge/official-bridge`):
//! - `soulshale-bridge/registry.json`: every registered block, item, block entity type, menu,
//!   entity type, fluid, attribute, mob effect, recipe type and recipe serializer (including
//!   entries registered by mods such as Create);
//! - `soulshale-bridge/world.json`: the block states and block entity data of a loaded box,
//!   written by the backend console command `soulshale-bridge dump <from> <to>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use soulshale_platform::fs;

/// File name of the compiled companion mod copied into the official install's `mods/`.
pub const BRIDGE_JAR: &str = "soulshale-bridge-1.0.0.jar";
/// Folder below the official install holding the bridge outputs and compiled bridge classes.
pub const BRIDGE_DIR: &str = "soulshale-bridge";

/// Where the bridge mod writes the registry snapshot.
pub fn registry_path(install_dir: &Path) -> PathBuf {
    install_dir.join(BRIDGE_DIR).join("registry.json")
}

/// Where the bridge mod writes the world snapshot of `soulshale-bridge dump`.
pub fn world_path(install_dir: &Path) -> PathBuf {
    install_dir.join(BRIDGE_DIR).join("world.json")
}

/// Every jar under `<install_dir>/libraries`, sorted: the class path for compiling the bridge
/// mod against the official NeoForge/Minecraft libraries.
pub fn library_jars(install_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut jars = Vec::new();
    let libraries = install_dir.join("libraries");
    collect_jars(&libraries, &mut jars)?;
    jars.sort();
    Ok(jars)
}

fn collect_jars(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_jars(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// The registry snapshot written by the companion mod on server start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegistrySnapshot {
    /// Registered block ids (`minecraft:stone`, `create:cogwheel`, ...).
    pub blocks: Vec<String>,
    /// Registered item ids.
    pub items: Vec<String>,
    /// Registered block entity type ids.
    pub block_entities: Vec<String>,
    /// Registered menu type ids.
    pub menus: Vec<String>,
    /// Registered entity type ids.
    pub entity_types: Vec<String>,
    /// Registered fluid ids.
    pub fluids: Vec<String>,
    /// Registered attribute ids.
    pub attributes: Vec<String>,
    /// Registered mob effect ids.
    pub mob_effects: Vec<String>,
    /// Registered recipe type ids.
    pub recipe_types: Vec<String>,
    /// Registered recipe serializer ids.
    pub recipe_serializers: Vec<String>,
    /// Block state properties of non-Vanilla blocks, by block id and property name.
    pub block_properties: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// Default state property values of non-Vanilla blocks, by block id and property name.
    pub block_default_states: BTreeMap<String, BTreeMap<String, String>>,
    /// Block entity type of non-Vanilla blocks that have one, by block id.
    pub block_entities_of_blocks: BTreeMap<String, String>,
    /// Create stress impact of non-Vanilla blocks, by block id (empty without Create).
    pub block_stress_impacts: BTreeMap<String, f64>,
    /// Create stress capacity of non-Vanilla blocks, by block id (empty without Create).
    pub block_stress_capacities: BTreeMap<String, f64>,
    /// Official NeoForge client block state ids (block state registry) of non-Vanilla blocks.
    pub official_block_states: BTreeMap<String, OfficialBlockStates>,
    /// Official NeoForge client item ids of non-Vanilla items.
    pub official_item_ids: BTreeMap<String, u16>,
    /// Official NeoForge client block entity type ids of non-Vanilla types.
    pub official_block_entity_type_ids: BTreeMap<String, u16>,
    /// Official NeoForge client menu type ids of non-Vanilla menus.
    pub official_menu_ids: BTreeMap<String, u16>,
}

/// Official block state ids of one modded block: its default state's property values and every
/// state with the client registry id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OfficialBlockStates {
    /// Property values of the block's default state.
    pub default: BTreeMap<String, String>,
    /// Every state with its official client registry id.
    pub states: Vec<OfficialBlockState>,
}

/// One block state of the official client registry.
#[derive(Clone, Debug, PartialEq)]
pub struct OfficialBlockState {
    /// Official NeoForge block state id.
    pub id: u16,
    /// Property values of the state.
    pub properties: BTreeMap<String, String>,
}

impl RegistrySnapshot {
    /// Parses `registry.json`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("bridge registry JSON: {e}"))?;
        Ok(Self {
            blocks: strings(&root, "blocks")?,
            items: strings(&root, "items")?,
            block_entities: strings(&root, "block_entities")?,
            menus: strings(&root, "menus")?,
            entity_types: strings(&root, "entity_types")?,
            fluids: strings(&root, "fluids")?,
            attributes: strings(&root, "attributes")?,
            mob_effects: strings(&root, "mob_effects")?,
            recipe_types: strings(&root, "recipe_types")?,
            recipe_serializers: strings(&root, "recipe_serializers")?,
            block_properties: block_properties(&root)?,
            block_default_states: string_map_map(&root, "block_default_states")?,
            block_entities_of_blocks: string_map(&root, "block_entities_of_blocks")?,
            block_stress_impacts: number_map(&root, "block_stress_impacts")?,
            block_stress_capacities: number_map(&root, "block_stress_capacities")?,
            official_block_states: official_block_states(&root)?,
            official_item_ids: id_map(&root, "official_item_ids")?,
            official_block_entity_type_ids: id_map(&root, "official_block_entity_type_ids")?,
            official_menu_ids: id_map(&root, "official_menu_ids")?,
        })
    }

    /// Reads and parses `registry.json`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text)
    }

    /// The number of entries in each registry: blocks, items, block entities, menus, entity
    /// types, fluids, attributes, mob effects, recipe types, recipe serializers.
    pub fn counts(&self) -> [usize; 10] {
        [
            self.blocks.len(),
            self.items.len(),
            self.block_entities.len(),
            self.menus.len(),
            self.entity_types.len(),
            self.fluids.len(),
            self.attributes.len(),
            self.mob_effects.len(),
            self.recipe_types.len(),
            self.recipe_serializers.len(),
        ]
    }

    fn categories(&self) -> [(&'static str, &[String]); 10] {
        [
            ("blocks", &self.blocks),
            ("items", &self.items),
            ("block_entities", &self.block_entities),
            ("menus", &self.menus),
            ("entity_types", &self.entity_types),
            ("fluids", &self.fluids),
            ("attributes", &self.attributes),
            ("mob_effects", &self.mob_effects),
            ("recipe_types", &self.recipe_types),
            ("recipe_serializers", &self.recipe_serializers),
        ]
    }

    /// One-line totals of the snapshot.
    pub fn summary(&self) -> String {
        let [
            blocks,
            items,
            block_entities,
            menus,
            entity_types,
            fluids,
            attributes,
            mob_effects,
            recipe_types,
            recipe_serializers,
        ] = self.counts();
        format!(
            "blocks={blocks} items={items} block_entities={block_entities} menus={menus} entity_types={entity_types} fluids={fluids} attributes={attributes} mob_effects={mob_effects} recipe_types={recipe_types} recipe_serializers={recipe_serializers}"
        )
    }

    /// Entries of one namespace: `(blocks, items, block_entities, menus, entity_types)` counts.
    pub fn namespace_counts(&self, namespace: &str) -> [usize; 5] {
        let prefix = format!("{namespace}:");
        let count = |list: &[String]| list.iter().filter(|name| name.starts_with(&prefix)).count();
        [
            count(&self.blocks),
            count(&self.items),
            count(&self.block_entities),
            count(&self.menus),
            count(&self.entity_types),
        ]
    }

    /// A report of one namespace: counts and up to `limit` sample names per category.
    pub fn namespace_report(&self, namespace: &str, limit: usize) -> String {
        let [blocks, items, block_entities, menus, entity_types] = self.namespace_counts(namespace);
        let prefix = format!("{namespace}:");
        let mut parts = vec![format!(
            "blocks={blocks} items={items} block_entities={block_entities} menus={menus} entity_types={entity_types}"
        )];
        for (label, list, count) in [
            ("blocks", &self.blocks, blocks),
            ("items", &self.items, items),
            ("block_entities", &self.block_entities, block_entities),
            ("menus", &self.menus, menus),
            ("entity_types", &self.entity_types, entity_types),
        ] {
            if count == 0 {
                continue;
            }
            let mut sample: Vec<&str> = list
                .iter()
                .filter(|name| name.starts_with(&prefix))
                .map(String::as_str)
                .take(limit)
                .collect();
            let truncated = count > sample.len();
            let mut text = sample.join(", ");
            if truncated {
                text.push_str(", ...");
            }
            parts.push(format!("{label}[{count}]: {text}"));
        }
        parts.join("; ")
    }

    /// The categories (`blocks`, `items`, ...) that contain the exact id `name`.
    pub fn find(&self, name: &str) -> Vec<&'static str> {
        self.categories()
            .into_iter()
            .filter(|(_, list)| list.iter().any(|entry| entry == name))
            .map(|(label, _)| label)
            .collect()
    }

    /// Whether any registry in the snapshot contains the exact id `name`.
    pub fn contains(&self, name: &str) -> bool {
        !self.find(name).is_empty()
    }
}

/// Optional id → registry id map (absent: empty map).
fn id_map(root: &serde_json::Value, key: &str) -> Result<BTreeMap<String, u16>, String> {
    let Some(value) = root.get(key) else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or_else(|| format!("bridge registry JSON: `{key}` is not an object"))?;
    object
        .iter()
        .map(|(name, value)| {
            let id = value
                .as_u64()
                .and_then(|id| u16::try_from(id).ok())
                .ok_or_else(|| format!("bridge registry JSON: `{key}.{name}` is not a u16 id"))?;
            Ok((name.clone(), id))
        })
        .collect()
}

/// Optional block id → `{default, states}` official state table (absent: empty map).
fn official_block_states(
    root: &serde_json::Value,
) -> Result<BTreeMap<String, OfficialBlockStates>, String> {
    let Some(value) = root.get("official_block_states") else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or("bridge registry JSON: `official_block_states` is not an object")?;
    let strings = |value: &serde_json::Value,
                   what: &str|
     -> Result<BTreeMap<String, String>, String> {
        let object = value
            .as_object()
            .ok_or_else(|| format!("bridge registry JSON: {what} is not an object"))?;
        object
            .iter()
            .map(|(name, value)| {
                value
                    .as_str()
                    .map(|text| (name.clone(), text.to_owned()))
                    .ok_or_else(|| format!("bridge registry JSON: {what}.{name} is not a string"))
            })
            .collect()
    };
    let mut out = BTreeMap::new();
    for (block, info) in object {
        let info = info.as_object().ok_or_else(|| {
            format!("bridge registry JSON: official_block_states.{block} is not an object")
        })?;
        let default = info
            .get("default")
            .map(|value| strings(value, &format!("official_block_states.{block}.default")))
            .transpose()?
            .unwrap_or_default();
        let entries = info
            .get("states")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| {
                format!(
                    "bridge registry JSON: official_block_states.{block}.states is not an array"
                )
            })?;
        let mut states = Vec::with_capacity(entries.len());
        for entry in entries {
            let id = entry
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .and_then(|id| u16::try_from(id).ok())
                .ok_or_else(|| format!("bridge registry JSON: official_block_states.{block}.states[].id is not a u16"))?;
            let properties = strings(
                entry.get("properties").ok_or_else(|| {
                    format!("bridge registry JSON: official_block_states.{block}.states[].properties is missing")
                })?,
                &format!("official_block_states.{block}.states[].properties"),
            )?;
            states.push(OfficialBlockState { id, properties });
        }
        out.insert(block.clone(), OfficialBlockStates { default, states });
    }
    Ok(out)
}

/// Optional block id → number map (absent: empty map).
fn number_map(root: &serde_json::Value, key: &str) -> Result<BTreeMap<String, f64>, String> {
    let Some(value) = root.get(key) else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or_else(|| format!("bridge registry JSON: `{key}` is not an object"))?;
    object
        .iter()
        .map(|(name, value)| {
            value
                .as_f64()
                .map(|number| (name.clone(), number))
                .ok_or_else(|| format!("bridge registry JSON: `{key}.{name}` is not a number"))
        })
        .collect()
}

/// Optional block id → string map (absent or empty: empty map).
fn string_map(root: &serde_json::Value, key: &str) -> Result<BTreeMap<String, String>, String> {
    let Some(value) = root.get(key) else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or_else(|| format!("bridge registry JSON: `{key}` is not an object"))?;
    object
        .iter()
        .map(|(name, value)| {
            value
                .as_str()
                .map(|text| (name.clone(), text.to_owned()))
                .ok_or_else(|| format!("bridge registry JSON: `{key}.{name}` is not a string"))
        })
        .collect()
}

/// Optional outer → inner string map (absent: empty map).
fn string_map_map(
    root: &serde_json::Value,
    key: &str,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, String> {
    let Some(value) = root.get(key) else {
        return Ok(BTreeMap::new());
    };
    let object = value
        .as_object()
        .ok_or_else(|| format!("bridge registry JSON: `{key}` is not an object"))?;
    let mut out = BTreeMap::new();
    for (name, inner) in object {
        let inner = inner
            .as_object()
            .ok_or_else(|| format!("bridge registry JSON: {key}.{name} is not an object"))?;
        let mut map = BTreeMap::new();
        for (field, value) in inner {
            map.insert(
                field.clone(),
                value
                    .as_str()
                    .ok_or_else(|| {
                        format!("bridge registry JSON: {key}.{name}.{field} is not a string")
                    })?
                    .to_owned(),
            );
        }
        out.insert(name.clone(), map);
    }
    Ok(out)
}

/// Optional block id → properties map (absent: empty map).
fn block_properties(
    root: &serde_json::Value,
) -> Result<BTreeMap<String, BTreeMap<String, Vec<String>>>, String> {
    let Some(value) = root.get("block_properties") else {
        return Ok(BTreeMap::new());
    };
    let blocks = value
        .as_object()
        .ok_or("bridge registry JSON: `block_properties` is not an object")?;
    let mut out = BTreeMap::new();
    for (block, props) in blocks {
        let props = props.as_object().ok_or_else(|| {
            format!("bridge registry JSON: block_properties.{block} is not an object")
        })?;
        let mut map = BTreeMap::new();
        for (name, values) in props {
            let list = values.as_array().ok_or_else(|| {
                format!("bridge registry JSON: block_properties.{block}.{name} is not an array")
            })?;
            let mut strings = Vec::with_capacity(list.len());
            for value in list {
                strings.push(
                    value
                        .as_str()
                        .ok_or_else(|| {
                            format!(
                                "bridge registry JSON: block_properties.{block}.{name} has a non-string value"
                            )
                        })?
                        .to_owned(),
                );
            }
            map.insert(name.clone(), strings);
        }
        out.insert(block.clone(), map);
    }
    Ok(out)
}

fn strings(root: &serde_json::Value, key: &str) -> Result<Vec<String>, String> {
    let array = root
        .get(key)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("bridge registry JSON: `{key}` is missing or not an array"))?;
    array
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("bridge registry JSON: `{key}` contains a non-string entry"))
        })
        .collect()
}

/// One non-air block of a world snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldBlock {
    /// Block position.
    pub x: i32,
    /// Block position.
    pub y: i32,
    /// Block position.
    pub z: i32,
    /// Block id (`create:cogwheel`).
    pub block: String,
    /// Block id with properties (`create:cogwheel[facing=north]`).
    pub state: String,
    /// Block entity type id when the position holds one.
    pub block_entity: Option<String>,
    /// The block entity's SNBT when the position holds one.
    pub nbt: Option<String>,
}

/// The world snapshot written by `soulshale-bridge dump <from> <to>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldSnapshot {
    /// Dimension id (`minecraft:overworld`).
    pub dimension: String,
    /// First corner (normalized).
    pub from: [i32; 3],
    /// Second corner (normalized).
    pub to: [i32; 3],
    /// The non-air blocks of the box.
    pub blocks: Vec<WorldBlock>,
}

impl WorldSnapshot {
    /// Parses `world.json`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let root: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("bridge world JSON: {e}"))?;
        let dimension = root
            .get("dimension")
            .and_then(serde_json::Value::as_str)
            .ok_or("bridge world JSON: `dimension` is missing")?
            .to_owned();
        let from = position(&root, "from")?;
        let to = position(&root, "to")?;
        let raw_blocks = root
            .get("blocks")
            .and_then(serde_json::Value::as_array)
            .ok_or("bridge world JSON: `blocks` is missing or not an array")?;
        let mut blocks = Vec::with_capacity(raw_blocks.len());
        for raw in raw_blocks {
            let text_field = |key: &str| -> Result<String, String> {
                raw.get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| format!("bridge world JSON: a block has no `{key}`"))
            };
            let int_field = |key: &str| -> Result<i32, String> {
                raw.get(key)
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok())
                    .ok_or_else(|| format!("bridge world JSON: a block has no `{key}`"))
            };
            blocks.push(WorldBlock {
                x: int_field("x")?,
                y: int_field("y")?,
                z: int_field("z")?,
                block: text_field("block")?,
                state: text_field("state")?,
                block_entity: raw
                    .get("block_entity")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                nbt: raw
                    .get("nbt")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
            });
        }
        Ok(Self {
            dimension,
            from,
            to,
            blocks,
        })
    }

    /// Reads and parses `world.json`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text)
    }

    /// Whether the given block id appears in the snapshot.
    pub fn contains_block(&self, block: &str) -> bool {
        self.blocks.iter().any(|entry| entry.block == block)
    }

    /// A one-line report of the snapshot and up to `limit` listed blocks.
    pub fn summary(&self, limit: usize) -> String {
        let total = self.blocks.len();
        let mut listed: Vec<String> = self
            .blocks
            .iter()
            .take(limit)
            .map(|block| {
                let mut text =
                    format!("{} at ({}, {}, {})", block.state, block.x, block.y, block.z);
                if let Some(be) = &block.block_entity {
                    text.push_str(&format!(" [block_entity={be}]"));
                }
                text
            })
            .collect();
        if total > limit {
            listed.push(format!("... {} more", total - limit));
        }
        let detail = if listed.is_empty() {
            "no non-air blocks".to_owned()
        } else {
            listed.join(", ")
        };
        format!(
            "{} ({},{},{}..{},{},{}) {total} block(s): {detail}",
            self.dimension,
            self.from[0],
            self.from[1],
            self.from[2],
            self.to[0],
            self.to[1],
            self.to[2]
        )
    }
}

fn position(root: &serde_json::Value, key: &str) -> Result<[i32; 3], String> {
    let array = root
        .get(key)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("bridge world JSON: `{key}` is missing or not an array"))?;
    let mut out = [0i32; 3];
    for (slot, value) in out.iter_mut().zip(array.iter()) {
        *slot = value
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .ok_or_else(|| format!("bridge world JSON: `{key}` has a non-integer coordinate"))?;
    }
    if array.len() != 3 {
        return Err(format!("bridge world JSON: `{key}` needs three numbers"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_registry_snapshot() {
        let text = r#"{
            "blocks": ["create:cogwheel", "minecraft:stone"],
            "items": ["create:andesite_alloy", "minecraft:diamond"],
            "block_entities": ["create:cogwheel", "minecraft:chest"],
            "menus": ["minecraft:generic_9x3"],
            "entity_types": ["minecraft:pig"],
            "fluids": ["minecraft:water"],
            "attributes": ["minecraft:generic.max_health"],
            "mob_effects": ["minecraft:speed"],
            "recipe_types": ["minecraft:crafting"],
            "recipe_serializers": ["minecraft:crafting_shaped"]
        }"#;
        let snapshot = RegistrySnapshot::parse(text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(snapshot.counts()[0], 2);
        assert_eq!(snapshot.namespace_counts("create"), [1, 1, 1, 0, 0]);
        assert_eq!(
            snapshot.find("create:cogwheel"),
            vec!["blocks", "block_entities"]
        );
        assert!(snapshot.contains("create:andesite_alloy"));
        assert!(!snapshot.contains("create:missing"));
        assert!(
            snapshot
                .namespace_report("create", 8)
                .contains("create:cogwheel")
        );
        assert!(snapshot.summary().contains("blocks=2"));
    }

    #[test]
    fn parses_a_world_snapshot() {
        let text = r#"{
            "dimension": "minecraft:overworld",
            "from": [5, 80, 7],
            "to": [5, 80, 7],
            "blocks": [{
                "x": 5, "y": 80, "z": 7,
                "block": "create:cogwheel",
                "state": "create:cogwheel[facing=north]",
                "block_entity": "create:cogwheel",
                "nbt": "{id:\"create:cogwheel\"}"
            }]
        }"#;
        let snapshot = WorldSnapshot::parse(text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(snapshot.dimension, "minecraft:overworld");
        assert!(snapshot.contains_block("create:cogwheel"));
        assert_eq!(
            snapshot.blocks[0].block_entity.as_deref(),
            Some("create:cogwheel")
        );
        assert!(
            snapshot
                .summary(8)
                .contains("create:cogwheel[facing=north]")
        );
        assert!(snapshot.summary(8).contains("block_entity=create:cogwheel"));
    }
}
