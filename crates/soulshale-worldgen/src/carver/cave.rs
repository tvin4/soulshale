//! `CaveWorldCarver`: branching tunnels with occasional rooms (1.21.1).

use serde_json::Value;
use soulshale_base::ChunkPos;
use soulshale_base::jcast;
use soulshale_base::math::{cos, sin};
use soulshale_base::random::{LegacyRandom, RandomSource};

use super::providers::{FloatProvider, HeightProvider, WorldGenerationContext};
use super::{Cuts, RANGE, Skip, block_x, block_z, probability};
use crate::Error;

/// `CaveWorldCarver` with its configuration (`cave` carver type) of 1.21.1:
/// `CaveCarverConfiguration` has `probability`, `y`, `yScale`, `lavaLevel`, `replaceable`,
/// `debugSettings`, `horizontalRadiusMultiplier`, `verticalRadiusMultiplier` and `floorLevel`.
#[derive(Clone, Debug, PartialEq)]
pub struct CaveCarver {
    /// 1.21.1 `minecraft:nether_cave` (`NetherWorldCarver`): cave bound 10, doubled thickness,
    /// tunnel Y scale 5.0 and no thickness bias.
    pub nether: bool,
    pub probability: f32,
    pub y: HeightProvider,
    pub y_scale: FloatProvider,
    pub horizontal_radius_multiplier: FloatProvider,
    pub vertical_radius_multiplier: FloatProvider,
    pub floor_level: FloatProvider,
}

impl CaveCarver {
    /// Parses `CaveWorldCarver.CODEC`.
    pub fn from_json(json: &Value) -> Result<Self, Error> {
        Self::from_json_kind(json, false)
    }

    /// Parses `NetherWorldCarver` (`minecraft:nether_cave`), which shares
    /// `CaveCarverConfiguration` with `cave`.
    pub fn from_json_nether(json: &Value) -> Result<Self, Error> {
        Self::from_json_kind(json, true)
    }

    fn from_json_kind(json: &Value, nether: bool) -> Result<Self, Error> {
        let get = |name: &str| {
            json.get(name)
                .ok_or_else(|| Error::new(format!("cave carver: missing field {name}")))
        };
        let y_scale = json
            .get("yScale")
            .or_else(|| json.get("y_scale"))
            .ok_or_else(|| Error::new("cave carver: missing field yScale"))?;
        Ok(Self {
            nether,
            probability: probability(json)?,
            y: HeightProvider::from_json(get("y")?)?,
            y_scale: FloatProvider::from_json(y_scale)?,
            horizontal_radius_multiplier: FloatProvider::from_json(get(
                "horizontal_radius_multiplier",
            )?)?,
            vertical_radius_multiplier: FloatProvider::from_json(get(
                "vertical_radius_multiplier",
            )?)?,
            floor_level: FloatProvider::from_json_in_range(get("floor_level")?, -1.0, 1.0)?,
        })
    }

    /// `CaveWorldCarver.getCaveBound()`; `NetherWorldCarver` returns 10.
    fn cave_bound(&self) -> i32 {
        if self.nether { 10 } else { 15 }
    }

    /// `CaveWorldCarver.getYScale()`; `NetherWorldCarver` returns 5.0.
    pub fn tunnel_y_scale(&self) -> f64 {
        if self.nether { 5.0 } else { 1.0 }
    }

    /// `CaveWorldCarver.carve(...)`: the ellipsoids go to `cuts`.
    pub(super) fn carve<R: RandomSource>(
        &self,
        context: &WorldGenerationContext,
        random: &mut R,
        source: ChunkPos,
        cuts: &mut impl Cuts,
    ) {
        let max_distance = (RANGE * 2 - 1) << 4;
        // `random.nextInt(random.nextInt(random.nextInt(getCaveBound()) + 1) + 1)`.
        let bound = random.next_int_bounded(self.cave_bound()) + 1;
        let bound = random.next_int_bounded(bound) + 1;
        let cave_count = random.next_int_bounded(bound);
        for _ in 0..cave_count {
            let x = f64::from(block_x(source, random.next_int_bounded(16)));
            let y = f64::from(self.y.sample(random, context));
            let z = f64::from(block_z(source, random.next_int_bounded(16)));
            let horizontal_radius_multiplier =
                f64::from(self.horizontal_radius_multiplier.sample(random));
            let vertical_radius_multiplier =
                f64::from(self.vertical_radius_multiplier.sample(random));
            let floor_level = f64::from(self.floor_level.sample(random));
            let tunnel = Tunnel {
                horizontal_radius_multiplier,
                vertical_radius_multiplier,
                floor_level,
            };
            let mut tunnels = 1;
            if random.next_int_bounded(4) == 0 {
                let y_scale = f64::from(self.y_scale.sample(random));
                let thickness = 1.0 + random.next_float() * 6.0;
                tunnel.create_room(x, y, z, thickness, y_scale, cuts);
                tunnels += random.next_int_bounded(4);
            }
            for _ in 0..tunnels {
                let horizontal_rotation = random.next_float() * jcast::d2f(std::f64::consts::TAU);
                let vertical_rotation = (random.next_float() - 0.5) / 4.0;
                let thickness = self.thickness(random);
                let distance = max_distance - random.next_int_bounded(max_distance / 4);
                tunnel.create_tunnel(
                    random.next_long(),
                    x,
                    y,
                    z,
                    thickness,
                    horizontal_rotation,
                    vertical_rotation,
                    0,
                    distance,
                    self.tunnel_y_scale(),
                    cuts,
                );
            }
        }
    }

    /// `CaveWorldCarver.getThickness(random)`; `NetherWorldCarver` doubles it without the
    /// one-in-ten bias.
    fn thickness<R: RandomSource>(&self, random: &mut R) -> f32 {
        let thickness = 2.0 * random.next_float() + random.next_float();
        if self.nether {
            thickness * 2.0
        } else if random.next_int_bounded(10) == 0 {
            thickness * (random.next_float() * random.next_float() * 3.0 + 1.0)
        } else {
            thickness
        }
    }
}

/// The per-cave constants of `createRoom`/`createTunnel`.
struct Tunnel {
    horizontal_radius_multiplier: f64,
    vertical_radius_multiplier: f64,
    floor_level: f64,
}

impl Tunnel {
    /// `CaveWorldCarver.shouldSkip(xd, yd, zd, floorLevel)`.
    fn skip(&self) -> Skip<'static> {
        Skip::Cave {
            floor_level: self.floor_level,
        }
    }

    /// `CaveWorldCarver.createRoom(...)`.
    fn create_room(
        &self,
        x: f64,
        y: f64,
        z: f64,
        thickness: f32,
        y_scale: f64,
        cuts: &mut impl Cuts,
    ) {
        let horizontal_radius =
            1.5 + f64::from(sin(f64::from(jcast::d2f(std::f64::consts::FRAC_PI_2))) * thickness);
        let vertical_radius = horizontal_radius * y_scale;
        cuts.room(
            x + 1.0,
            y,
            z,
            horizontal_radius,
            vertical_radius,
            self.skip(),
        );
    }

    /// `CaveWorldCarver.createTunnel(...)`.
    #[allow(clippy::too_many_arguments, reason = "Vanilla's method parameters")]
    fn create_tunnel(
        &self,
        tunnel_seed: i64,
        mut x: f64,
        mut y: f64,
        mut z: f64,
        thickness: f32,
        mut horizontal_rotation: f32,
        mut vertical_rotation: f32,
        step: i32,
        dist: i32,
        y_scale: f64,
        cuts: &mut impl Cuts,
    ) {
        let start = cuts.mark();
        // `RandomSource.create(seed)`: a `LegacyRandomSource`, the same LCG as the legacy source.
        let mut random = LegacyRandom::new(tunnel_seed);
        let split_point = random.next_int_bounded(dist / 2) + dist / 4;
        let steep = random.next_int_bounded(6) == 0;
        let mut y_rota = 0.0_f32;
        let mut x_rota = 0.0_f32;
        for current_step in step..dist {
            let horizontal_radius = 1.5
                + f64::from(
                    sin(f64::from(
                        jcast::d2f(std::f64::consts::PI) * jcast::i2f(current_step)
                            / jcast::i2f(dist),
                    )) * thickness,
                );
            let vertical_radius = horizontal_radius * y_scale;
            let cos_x = cos(f64::from(vertical_rotation));
            x += f64::from(cos(f64::from(horizontal_rotation)) * cos_x);
            y += f64::from(sin(f64::from(vertical_rotation)));
            z += f64::from(sin(f64::from(horizontal_rotation)) * cos_x);
            vertical_rotation *= if steep { 0.92 } else { 0.7 };
            vertical_rotation += x_rota * 0.1;
            horizontal_rotation += y_rota * 0.1;
            x_rota *= 0.9;
            y_rota *= 0.75;
            x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
            y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
            if current_step == split_point && thickness > 1.0 {
                let own_end = cuts.mark();
                for side in [-1.0_f32, 1.0] {
                    let branch_seed = random.next_long();
                    let branch_thickness = random.next_float() * 0.5 + 0.5;
                    self.create_tunnel(
                        branch_seed,
                        x,
                        y,
                        z,
                        branch_thickness,
                        horizontal_rotation + side * jcast::d2f(std::f64::consts::FRAC_PI_2),
                        vertical_rotation / 3.0,
                        current_step,
                        dist,
                        1.0,
                        cuts,
                    );
                }
                cuts.close(start, own_end);
                return;
            }
            if random.next_int_bounded(4) != 0
                && !cuts.step(
                    (current_step, dist, thickness),
                    x,
                    y,
                    z,
                    horizontal_radius * self.horizontal_radius_multiplier,
                    vertical_radius * self.vertical_radius_multiplier,
                    self.skip(),
                )
            {
                return;
            }
        }
        let end = cuts.mark();
        cuts.close(start, end);
    }
}
