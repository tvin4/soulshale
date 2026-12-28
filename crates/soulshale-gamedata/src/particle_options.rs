//! Particle options (`ParticleTypes.CODEC`): the options of a particle type read like the
//! types' map codecs (from NBT, the `/particle` argument and data pack JSON converted to NBT)
//! and written like their stream codecs.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

use soulshale_base::BlockPos;
use soulshale_base::Vec3;
use soulshale_data::block::BlockId;
use soulshale_data::names;
use soulshale_data::registry::qualify;
use soulshale_nbt::{Compound, List, Tag};
use soulshale_protocol::codec::{Encode, write_varint};
use soulshale_protocol::packets::play::clientbound::LevelParticles;
use soulshale_protocol::packets::play::clientbound::Particle;

/// Why particle options do not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionsError {
    /// The particle type is unknown.
    NotFound,
    /// The options do not fit the type (the codec's message).
    Invalid(String),
}

fn invalid(message: String) -> OptionsError {
    OptionsError::Invalid(message)
}

/// The options compound of a particle and its SNBT for error messages.
struct Options<'a> {
    map: &'a Compound,
}

impl Options<'_> {
    fn snbt(&self) -> String {
        soulshale_nbt::snbt::to_string(&Tag::Compound(self.map.clone()))
    }

    /// `fieldOf(key)`.
    fn get(&self, key: &str) -> Result<&Tag, OptionsError> {
        self.map
            .get(key)
            .ok_or_else(|| invalid(format!("No key {key} in MapLike[{}]", self.snbt())))
    }
}

fn number(tag: &Tag) -> Result<f64, OptionsError> {
    match *tag {
        Tag::Byte(v) => Ok(f64::from(v)),
        Tag::Short(v) => Ok(f64::from(v)),
        Tag::Int(v) => Ok(f64::from(v)),
        // `Number.doubleValue` of a long; precision loss is Java's too.
        Tag::Long(v) => Ok(v as f64),
        Tag::Float(v) => Ok(f64::from(v)),
        Tag::Double(v) => Ok(v),
        _ => Err(invalid(format!(
            "Not a number: {}",
            soulshale_nbt::snbt::to_string(tag)
        ))),
    }
}

/// `Codec.FLOAT`.
fn float(tag: &Tag) -> Result<f32, OptionsError> {
    number(tag).map(|v| v as f32)
}

/// `Codec.INT` (`Number.intValue`: Java's narrowing casts).
fn int(tag: &Tag) -> Result<i32, OptionsError> {
    match *tag {
        Tag::Byte(v) => Ok(i32::from(v)),
        Tag::Short(v) => Ok(i32::from(v)),
        Tag::Int(v) => Ok(v),
        Tag::Long(v) => Ok(v as i32),
        Tag::Float(v) => Ok(v as i32),
        Tag::Double(v) => Ok(v as i32),
        _ => Err(invalid(format!(
            "Not a number: {}",
            soulshale_nbt::snbt::to_string(tag)
        ))),
    }
}

/// A list of exactly `n` numbers (`Util.fixedSize`).
fn numbers(tag: &Tag, n: usize) -> Result<Vec<f64>, OptionsError> {
    let items: Vec<&Tag> = match tag {
        Tag::List(List(items)) => items.iter().collect(),
        _ => {
            return Err(invalid(format!(
                "Not a list: {}",
                soulshale_nbt::snbt::to_string(tag)
            )));
        }
    };
    if items.len() != n {
        return Err(invalid(format!(
            "Input is not a list of {n} elements: {}",
            soulshale_nbt::snbt::to_string(tag)
        )));
    }
    items.into_iter().map(number).collect()
}

/// `ARGB.as8BitChannel`: `floor(v * 255)` in the low byte.
fn channel(v: f64) -> i32 {
    let v = (v as f32 * 255.0).floor();
    (v as i32) & 0xFF
}

/// `ARGB.colorFromFloat(alpha, red, green, blue)`.
fn color_from_floats(a: f64, r: f64, g: f64, b: f64) -> i32 {
    (channel(a) << 24) | (channel(r) << 16) | (channel(g) << 8) | channel(b)
}

/// `ExtraCodecs.ARGB_COLOR_CODEC`: an int or `[r, g, b, a]`.
fn argb(tag: &Tag) -> Result<i32, OptionsError> {
    if let Ok(v) = int(tag) {
        return Ok(v);
    }
    match numbers(tag, 4)?.as_slice() {
        [r, g, b, a] => Ok(color_from_floats(*a, *r, *g, *b)),
        _ => Err(invalid("Not a color".to_owned())),
    }
}

/// `ExtraCodecs.VECTOR3F` (`[x, y, z]`); a packed RGB int is also accepted for the dust colors
/// of older data packs.
fn vector3f(tag: &Tag) -> Result<[f32; 3], OptionsError> {
    if let Tag::List(List(items)) = tag
        && items.len() == 3
    {
        return Ok([float(&items[0])?, float(&items[1])?, float(&items[2])?]);
    }
    if let Ok(v) = int(tag) {
        let channel = |shift: u32| ((v >> shift) & 0xFF) as f32 / 255.0;
        return Ok([channel(16), channel(8), channel(0)]);
    }
    Err(invalid(format!(
        "Input is not a list of 3 elements: {}",
        soulshale_nbt::snbt::to_string(tag)
    )))
}

/// `ScalableParticleOptionsBase.SCALE`.
fn scale(tag: &Tag) -> Result<f32, OptionsError> {
    let v = float(tag)?;
    if (0.01..=4.0).contains(&v) {
        Ok(v)
    } else {
        Err(invalid(format!(
            "Value must be within range [0.01;4.0]: {v}"
        )))
    }
}

/// `BlockParticleOption.BLOCK_STATE_CODEC`: a state compound or a block id.
fn block_state(tag: &Tag) -> Result<u16, OptionsError> {
    let unknown = |name: &str| {
        invalid(format!(
            "Unknown registry key in ResourceKey[minecraft:root / minecraft:block]: {name}"
        ))
    };
    match tag {
        Tag::String(name) => BlockId::by_name(name)
            .map(|b| b.default_state().0)
            .ok_or_else(|| unknown(name)),
        Tag::Compound(c) => {
            let name = c
                .get("Name")
                .and_then(Tag::as_str)
                .ok_or_else(|| invalid("No key Name in MapLike".to_owned()))?;
            if BlockId::by_name(name).is_none() {
                return Err(unknown(name));
            }
            let mut fixed = c.clone();
            fixed.insert("Name", Tag::String(qualify(name).into_owned()));
            Ok(soulshale_block::read_block_state(&fixed).0)
        }
        _ => Err(invalid(format!(
            "Not a block state: {}",
            soulshale_nbt::snbt::to_string(tag)
        ))),
    }
}

/// `ItemStackTemplate.CODEC` written by its stream codec. Component changes are not sent.
fn item(tag: &Tag, out: &mut Vec<u8>) -> Result<(), OptionsError> {
    let (id, count) = match tag {
        Tag::String(id) => (id.clone(), 1),
        Tag::Compound(c) => {
            let id = c
                .get("id")
                .and_then(Tag::as_str)
                .ok_or_else(|| invalid("No key id in MapLike".to_owned()))?;
            let count = match c.get("count") {
                Some(t) => int(t)?,
                None => 1,
            };
            if !(1..=99).contains(&count) {
                return Err(invalid(format!("Value {count} outside of range [1:99]")));
            }
            (id.to_owned(), count)
        }
        _ => {
            return Err(invalid(format!(
                "Not an item: {}",
                soulshale_nbt::snbt::to_string(tag)
            )));
        }
    };
    let item = soulshale_data::registry::ITEM.id(&id).ok_or_else(|| {
        invalid(format!(
            "Unknown registry key in ResourceKey[minecraft:root / minecraft:item]: {id}"
        ))
    })?;
    // 1.21.1 `ItemStack.STREAM_CODEC`: count first (0 is the empty stack), then the item id,
    // then the (empty) component patch.
    write_varint(out, count);
    write_varint(out, i32::from(item));
    write_varint(out, 0);
    write_varint(out, 0);
    Ok(())
}

/// `VibrationParticleOption`: a block destination (entity sources are refused) and the
/// arrival time.
fn vibration(options: &Options<'_>, out: &mut Vec<u8>) -> Result<(), OptionsError> {
    let Tag::Compound(destination) = options.get("destination")? else {
        return Err(invalid("Not a map".to_owned()));
    };
    let kind = destination
        .get("type")
        .and_then(Tag::as_str)
        .map(qualify)
        .ok_or_else(|| invalid("No key type in MapLike".to_owned()))?;
    if kind == names::command_argument_type::ENTITY {
        return Err(invalid(
            "Entity position sources are not allowed".to_owned(),
        ));
    }
    if kind != names::particle_type::BLOCK {
        return Err(invalid(format!(
            "Unknown registry key in ResourceKey[minecraft:root / minecraft:position_source_type]: {kind}"
        )));
    }
    let pos: Vec<i32> = match destination.get("pos") {
        Some(Tag::IntArray(v)) => v.clone(),
        Some(Tag::List(List(v))) => v.iter().map(int).collect::<Result<_, _>>()?,
        _ => return Err(invalid("No key pos in MapLike".to_owned())),
    };
    let [x, y, z] = pos.as_slice() else {
        return Err(invalid(format!("Input is not a list of 3 ints: {pos:?}")));
    };
    let arrival = int(options.get("arrival_in_ticks")?)?;
    write_varint(out, 0);
    BlockPos::new(*x, *y, *z).as_long().encode(out);
    write_varint(out, arrival);
    Ok(())
}

/// The particle type `id` names; the type looked up last answers again without a search, as
/// plugins send one particle many times in a row.
fn particle_type(id: &str) -> Option<u16> {
    thread_local! {
        static LAST: std::cell::Cell<Option<(&'static str, u16)>> = const { std::cell::Cell::new(None) };
    }
    if let Some((name, kind)) = LAST.get()
        && name == id
    {
        return Some(kind);
    }
    let kind = soulshale_data::registry::PARTICLE_TYPE.id(id)?;
    if let Some(name) = soulshale_data::registry::PARTICLE_TYPE.name(kind)
        && name == id
    {
        LAST.set(Some((name, kind)));
    }
    Some(kind)
}

/// `ParticleArgument.readParticle`: the type's map codec over the options (an empty compound
/// when none are given), written by its stream codec.
pub fn from_options(id: &str, given: Option<&Compound>) -> Result<Particle, OptionsError> {
    let kind = particle_type(id).ok_or(OptionsError::NotFound)?;
    let empty = Compound::new();
    let o = Options {
        map: given.unwrap_or(&empty),
    };
    let mut out = Vec::new();
    let path = id.strip_prefix("minecraft:").unwrap_or(id);
    // 1.21.1 particle stream codecs (`ParticleTypes.STREAM_CODEC`). `effect`, `instant_effect`,
    // `flash`, `dragon_breath` and the other simple types carry no options.
    match path {
        "block" | "block_marker" | "falling_dust" | "dust_pillar" => {
            let state = block_state(o.get("block_state")?)?;
            write_varint(
                &mut out,
                i32::from(soulshale_data::dynamic::wire_state(state)),
            );
        }
        "entity_effect" => argb(o.get("color")?)?.encode(&mut out),
        "dust" => {
            for c in vector3f(o.get("color")?)? {
                c.encode(&mut out);
            }
            scale(o.get("scale")?)?.encode(&mut out);
        }
        "dust_color_transition" => {
            for c in vector3f(o.get("from_color")?)? {
                c.encode(&mut out);
            }
            for c in vector3f(o.get("to_color")?)? {
                c.encode(&mut out);
            }
            scale(o.get("scale")?)?.encode(&mut out);
        }
        "sculk_charge" => float(o.get("roll")?)?.encode(&mut out),
        "shriek" => write_varint(&mut out, int(o.get("delay")?)?),
        "vibration" => vibration(&o, &mut out)?,
        "item" => item(o.get("item")?, &mut out)?,
        _ => {}
    }
    Ok(Particle {
        kind: i32::from(kind),
        options: out,
    })
}

/// The packet of `sendParticles(particle, false, false, x, y, z, count, xDist, yDist, zDist,
/// speed)`.
pub fn packet(particle: Particle, pos: Vec3, count: i32, dist: Vec3, speed: f64) -> LevelParticles {
    let speed = speed as f32;
    LevelParticles {
        particle,
        override_limiter: false,
        x: pos.x,
        y: pos.y,
        z: pos.z,
        x_dist: dist.x as f32,
        y_dist: dist.y as f32,
        z_dist: dist.z as f32,
        max_speed: speed,
        count,
    }
}
