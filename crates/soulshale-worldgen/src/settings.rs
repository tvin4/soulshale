//! `NoiseGeneratorSettings` and `NoiseRouter` from `worldgen/noise_settings`.

use std::sync::Arc;

use serde_json::Value;
use soulshale_chunk::slots::{DensitySource, PluginDensity};
use soulshale_base::jcast;
use soulshale_data::block::BlockState;
use soulshale_data::names;
use soulshale_datapack::LoadedPacks;

use crate::Error;
use crate::biome::climate::{Parameter, parameter_bounds, quantize_coord};
use crate::blocks::parse_block_state;
use crate::density::{DensityFunction, DensityParser, External, ExternalDensity};
use crate::volume::DensityVolume;

/// `NoiseRouter`: the density functions the generator samples.
#[derive(Clone, Debug)]
pub struct NoiseRouter {
    pub temperature: DensityFunction,
    pub vegetation: DensityFunction,
    pub continents: DensityFunction,
    pub erosion: DensityFunction,
    pub depth: DensityFunction,
    pub ridges: DensityFunction,
    pub chunk_surface_level: DensityFunction,
    pub final_density: DensityFunction,
}

/// `Aquifer.Config`.
#[derive(Clone, Debug)]
pub struct AquiferConfig {
    pub barrier: DensityFunction,
    pub fluid_level_floodedness: DensityFunction,
    pub fluid_level_spread: DensityFunction,
    pub lava: DensityFunction,
    pub exclusion: DensityFunction,
    pub surface_level: DensityFunction,
}

/// `SpawnTargetPoint`: climate intervals the spawn search aims for, per density function.
#[derive(Clone, Debug)]
pub struct SpawnTargetPoint {
    /// `parameters`: each function with the interval its value should lie in.
    pub parameters: Vec<(DensityFunction, Parameter)>,
    /// `Climate.ParameterPoint.offset`: a quantized tie-breaker added to the fitness.
    pub offset: i64,
}

/// `NoiseGeneratorSettings` (debug functions are not needed for generation).
#[derive(Clone, Debug)]
pub struct NoiseGeneratorSettings {
    /// `noise.min_y`.
    pub min_y: i32,
    /// `noise.height`.
    pub height: i32,
    /// `default_block`: only in settings before 26.4, where the material rule ends in the
    /// solid block instead ([`crate::material::MaterialSystem::default_block`]).
    pub default_block: Option<BlockState>,
    pub default_fluid: BlockState,
    pub router: NoiseRouter,
    /// The `material_rule` value: a `worldgen/material_rule` id or an inline rule.
    pub material_rule: Value,
    pub sea_level: i32,
    pub aquifers: Option<AquiferConfig>,
    pub legacy_random_source: bool,
    /// `disable_mob_generation`: no animals when a chunk is generated (`spawnOriginalMobs`).
    pub disable_mob_generation: bool,
    /// `spawn_target`: where `NoiseSpawnFinder` looks for the dimension origin (empty: chunk
    /// 0, 0).
    pub spawn_target: Vec<SpawnTargetPoint>,
    /// `worldgen/density_function` entries (by id) the generator compiles a plugin's function
    /// for wherever a function references them ([`Self::replace_densities`]).
    pub replaced: Vec<(String, DensityFunction)>,
}

fn field<'v>(json: &'v Value, name: &str) -> Result<&'v Value, Error> {
    json.get(name)
        .ok_or_else(|| Error::new(format!("noise settings: missing field {name}")))
}

fn int(json: &Value, name: &str) -> Result<i32, Error> {
    field(json, name)?
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| Error::new(format!("noise settings: {name} is not an int")))
}

/// An optional list field (missing: empty).
fn list<'v>(json: &'v Value, name: &str) -> Result<&'v [Value], Error> {
    match json.get(name) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| Error::new(format!("noise settings: {name} is not a list"))),
    }
}

fn boolean(json: &Value, name: &str) -> Result<bool, Error> {
    field(json, name)?
        .as_bool()
        .ok_or_else(|| Error::new(format!("noise settings: {name} is not a boolean")))
}

impl NoiseGeneratorSettings {
    /// The `worldgen/noise_settings` entry `id` of `packs`.
    pub fn load(packs: &LoadedPacks, id: &str) -> Result<Self, Error> {
        let entry = packs
            .registry(names::registry::WORLDGEN_NOISE_SETTINGS)
            .and_then(|r| r.get(id))
            .ok_or_else(|| Error::new(format!("unknown noise settings {id}")))?;
        let json: Value = serde_json::from_str(entry.json.get())
            .map_err(|e| Error::new(format!("noise settings {id}: {e}")))?;
        Self::from_json(&json, &mut DensityParser::new(packs))
    }

    /// The settings a generator's `settings` field holds (`NoiseGeneratorSettings.CODEC`, a
    /// `RegistryFileCodec`): a `worldgen/noise_settings` id or inline settings, whose density
    /// functions may again be references or inline.
    pub fn from_holder(packs: &LoadedPacks, json: &Value) -> Result<Self, Error> {
        match json {
            Value::String(id) => Self::load(packs, id),
            Value::Object(_) => Self::from_json(json, &mut DensityParser::new(packs)),
            _ => Err(Error::new(format!(
                "noise settings: expected an id or an object, got {json}"
            ))),
        }
    }

    /// Parses inline noise settings.
    pub fn from_json(json: &Value, parser: &mut DensityParser<'_>) -> Result<Self, Error> {
        let noise = field(json, "noise")?;
        let min_y = int(noise, "min_y")?;
        let height = int(noise, "height")?;
        if height % 16 != 0 || min_y % 16 != 0 || height < 0 {
            return Err(Error::new(
                "noise settings: min_y and height must be multiples of 16",
            ));
        }
        // 1.21.1 sizes (`size_horizontal`, `size_vertical`; 26.x fixed them at 1 and 2). The
        // `interpolated` cell is `QuartPos.toBlock(size) = 4 * size`.
        let int_or = |value: &Value, name: &str, default: i32| {
            value
                .get(name)
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(default)
        };
        let cell_xz = 4 * int_or(noise, "size_horizontal", 1).max(1);
        let cell_y = 4 * int_or(noise, "size_vertical", 2).max(1);
        parser.set_cell_size(cell_xz, cell_y);

        let router_json = field(json, "noise_router")?;
        // 1.21.1 keeps the aquifer reconstruction and vein functions in the router and the
        // surface rule in `surface_rule`; 26.x moved them into `aquifers`/`material_rule`.
        let legacy = router_json.get("chunk_surface_level").is_none();
        let (router, aquifers, material_rule) = if legacy {
            let temperature = parser.parse(field(router_json, "temperature")?)?;
            let vegetation = parser.parse(field(router_json, "vegetation")?)?;
            let continents = parser.parse(field(router_json, "continents")?)?;
            let erosion = parser.parse(field(router_json, "erosion")?)?;
            let depth = parser.parse(field(router_json, "depth")?)?;
            let ridges = parser.parse(field(router_json, "ridges")?)?;
            let final_density = parser.parse(field(router_json, "final_density")?)?;
            // 1.21.1 `NoiseChunk.preliminarySurfaceLevel`: scan from `minY + height` down by
            // the cell height for `initial_density_without_jaggedness > 0.390625`.
            let top_density = serde_json::json!({
                "type": "minecraft:sub",
                "argument1": field(router_json, "initial_density_without_jaggedness")?.clone(),
                "argument2": 0.390625,
            });
            let preliminary = parser.parse(&serde_json::json!({
                "type": "minecraft:find_top_surface",
                "cell_height": cell_y,
                "density": top_density,
                "upper_bound": min_y + height,
                "lower_bound": min_y,
            }))?;
            let router = NoiseRouter {
                temperature,
                vegetation,
                continents,
                erosion,
                depth,
                ridges,
                chunk_surface_level: preliminary.clone(),
                final_density,
            };
            let aquifers = if json
                .get("aquifers_enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true)
            {
                // `Aquifer.NoiseBasedAquifer` (1.21.1): the exclusion of the fluid surface is
                // `min(-0.225 - erosion, max(depth - 0.9, 0))`, the surface level the
                // preliminary surface height.
                let exclusion_json = serde_json::json!({
                    "type": "minecraft:min",
                    "argument1": {
                        "type": "minecraft:sub",
                        "argument1": -0.225,
                        "argument2": field(router_json, "erosion")?.clone(),
                    },
                    "argument2": {
                        "type": "minecraft:max",
                        "argument1": {
                            "type": "minecraft:sub",
                            "argument1": field(router_json, "depth")?.clone(),
                            "argument2": 0.9,
                        },
                        "argument2": 0.0,
                    },
                });
                Some(AquiferConfig {
                    barrier: parser.parse(field(router_json, "barrier")?)?,
                    fluid_level_floodedness: parser.parse(field(router_json, "fluid_level_floodedness")?)?,
                    fluid_level_spread: parser.parse(field(router_json, "fluid_level_spread")?)?,
                    lava: parser.parse(field(router_json, "lava")?)?,
                    exclusion: parser.parse(&exclusion_json)?,
                    surface_level: preliminary,
                })
            } else {
                None
            };
            (router, aquifers, field(json, "surface_rule")?.clone())
        } else {
            let df = |parser: &mut DensityParser<'_>, name: &str| parser.parse(field(router_json, name)?);
            let router = NoiseRouter {
                temperature: df(parser, "temperature")?,
                vegetation: df(parser, "vegetation")?,
                continents: df(parser, "continents")?,
                erosion: df(parser, "erosion")?,
                depth: df(parser, "depth")?,
                ridges: df(parser, "ridges")?,
                chunk_surface_level: df(parser, "chunk_surface_level")?,
                final_density: df(parser, "final_density")?,
            };
            let aquifers = match json.get("aquifers") {
                None => None,
                Some(a) => Some(AquiferConfig {
                    barrier: parser.parse(field(a, "barrier")?)?,
                    fluid_level_floodedness: parser.parse(field(a, "fluid_level_floodedness")?)?,
                    fluid_level_spread: parser.parse(field(a, "fluid_level_spread")?)?,
                    lava: parser.parse(field(a, "lava")?)?,
                    exclusion: parser.parse(field(a, "exclusion")?)?,
                    surface_level: parser.parse(field(a, "surface_level")?)?,
                }),
            };
            (router, aquifers, field(json, "material_rule")?.clone())
        };
        let spawn_target = list(json, "spawn_target")?
            .iter()
            .map(|point| {
                let entries = point
                    .as_object()
                    .ok_or_else(|| Error::new("noise settings: spawn target is not a map"))?;
                let mut parameters = Vec::new();
                let mut offset = 0_i64;
                for (function, bounds) in entries {
                    if legacy {
                        // 1.21.1 `Climate.ParameterPoint`: the six climate parameters mapped to
                        // the router's functions and a quantized `offset` fitness bias.
                        let existing = match function.as_str() {
                            "temperature" => router.temperature.clone(),
                            "humidity" => router.vegetation.clone(),
                            "continentalness" => router.continents.clone(),
                            "erosion" => router.erosion.clone(),
                            "depth" => router.depth.clone(),
                            "weirdness" => router.ridges.clone(),
                            "offset" => {
                                let value = bounds.as_f64().ok_or_else(|| {
                                    Error::new("noise settings: spawn target offset is not a number")
                                })?;
                                offset = quantize_coord(jcast::d2f(value));
                                continue;
                            }
                            other => {
                                return Err(Error::new(format!(
                                    "noise settings: unknown spawn target parameter {other}"
                                )));
                            }
                        };
                        let (min, max) = parameter_bounds(bounds).ok_or_else(|| {
                            Error::new(format!("noise settings: invalid spawn target {bounds}"))
                        })?;
                        parameters.push((existing, Parameter::span(min, max)?));
                    } else {
                        let (min, max) = parameter_bounds(bounds).ok_or_else(|| {
                            Error::new(format!("noise settings: invalid spawn target {bounds}"))
                        })?;
                        parameters.push((
                            parser.parse(&Value::String(function.clone()))?,
                            Parameter::span(min, max)?,
                        ));
                    }
                }
                Ok(SpawnTargetPoint { parameters, offset })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self {
            min_y,
            height,
            default_block: json
                .get("default_block")
                .map(parse_block_state)
                .transpose()?,
            default_fluid: parse_block_state(field(json, "default_fluid")?)?,
            router,
            material_rule,
            sea_level: int(json, "sea_level")?,
            aquifers,
            legacy_random_source: boolean(json, "legacy_random_source")?,
            disable_mob_generation: json
                .get("disable_mob_generation")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            spawn_target,
            replaced: Vec::new(),
        })
    }

    /// Makes the generator sample a plugin's `densities` instead of the named functions they
    /// replace: a field of the noise router here, a `worldgen/density_function` entry of
    /// `packs` wherever a function the generator compiles references it. An error for an
    /// unknown router field or entry, a target given twice or invalid bounds.
    pub fn replace_densities(
        &mut self,
        packs: &LoadedPacks,
        densities: &[PluginDensity],
    ) -> Result<(), Error> {
        for (i, density) in densities.iter().enumerate() {
            let err = |what: &str| {
                Error::new(format!(
                    "plugin density function {} for {}: {what}",
                    density.function, density.target
                ))
            };
            if densities[..i].iter().any(|d| d.target == density.target) {
                return Err(err("the target is replaced twice"));
            }
            let external = External::new(
                &density.function,
                Arc::new(PluginSampler(Arc::clone(&density.source))),
                density.min,
                density.max,
                density.axes,
            )
            .ok_or_else(|| err("invalid bounds"))?;
            let function = DensityFunction::external(external);
            let router = &mut self.router;
            let field = match density.target.as_str() {
                "temperature" => &mut router.temperature,
                "vegetation" => &mut router.vegetation,
                "continents" => &mut router.continents,
                "erosion" => &mut router.erosion,
                "depth" => &mut router.depth,
                "ridges" => &mut router.ridges,
                "chunk_surface_level" => &mut router.chunk_surface_level,
                "final_density" => &mut router.final_density,
                id if id.contains(':') => {
                    packs
                        .registry(names::registry::WORLDGEN_DENSITY_FUNCTION)
                        .and_then(|r| r.get(id))
                        .ok_or_else(|| err("no such density function"))?;
                    self.replaced.push((id.to_owned(), function));
                    continue;
                }
                _ => return Err(err("no such noise router field")),
            };
            *field = function;
        }
        Ok(())
    }
}

/// A plugin's density function as the density program samples it.
#[derive(Debug)]
struct PluginSampler(Arc<dyn DensitySource>);

impl ExternalDensity for PluginSampler {
    fn sample_volume(&self, out: &mut [f32], v: &DensityVolume) {
        self.0.sample(
            [v.min_x, v.min_y, v.min_z],
            [v.step_x, v.step_y, v.step_z],
            [v.size_x, v.size_y, v.size_z],
            out,
        );
    }
}
