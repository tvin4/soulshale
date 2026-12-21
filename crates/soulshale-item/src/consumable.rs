//! The item components of eating and drinking, ported to 1.21.1: `food` (`FoodProperties`:
//! nutrition, saturation, eat seconds, `using_converts_to` and possible effects) and the
//! consumable view synthesised from the item's food/use animation defaults.
//!
//! What consuming does is `soulshale_game::player::using` for players and
//! [`crate::effect::consume`] for the status effects.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Vanilla's numeric casts: `as` truncates, saturates and rounds like Java's primitive conversions"
)]

use std::borrow::Cow;

use soulshale_data::item::ConsumeEffectInfo;
use soulshale_protocol::codec::Reader;
use soulshale_protocol::components::ids;

use crate::effect::{EffectInstance, MobEffect};
use crate::item::{self, ItemStack};
use crate::tags::TagSource;

/// A sound event of a component: a registered name or an inline one.
pub type Sound = Cow<'static, str>;

/// One `ConsumeEffect`.
#[derive(Clone, Debug, PartialEq)]
pub enum ConsumeEffect {
    /// `apply_effects` with its probability.
    Apply(Vec<EffectInstance>, f32),
    /// `remove_effects`.
    Remove(Vec<MobEffect>),
    /// `clear_all_effects`.
    ClearAll,
    /// `teleport_randomly` with its diameter and `directional_particles`.
    Teleport(f32, bool),
    /// `play_sound`.
    PlaySound(Sound),
}

/// The `consumable` component.
#[derive(Clone, Debug, PartialEq)]
pub struct Consumable {
    pub consume_seconds: f32,
    /// `animation` is `drink` (the drink game event and the fixed volume).
    pub drink: bool,
    pub sound: Sound,
    pub has_consume_particles: bool,
    pub effects: Vec<ConsumeEffect>,
}

impl Consumable {
    /// `consumeTicks`.
    #[inline]
    pub fn consume_ticks(&self) -> i32 {
        (self.consume_seconds * 20.0) as i32
    }

    /// `shouldEmitParticlesAndSounds(useItemRemainingTicks)`.
    #[inline]
    pub fn should_emit(&self, remaining: i32) -> bool {
        let total = self.consume_ticks();
        let wait = (total as f32 * 0.218_75) as i32;
        total.saturating_sub(remaining) > wait && remaining % 4 == 0
    }
}

/// The value of a component in the stack's patch.
#[derive(Debug)]
pub enum Patched<'a> {
    Value(&'a [u8]),
    /// The patch removes the item's default.
    Removed,
    /// The patch does not touch it: the item's default counts.
    Default,
}

/// The patched value of the component `id`.
pub fn patched(stack: &ItemStack, id: u16) -> Patched<'_> {
    match stack.patch() {
        Some(p) => match p.get(id) {
            Some(v) => Patched::Value(v),
            None if p.is_removed(id) => Patched::Removed,
            None => Patched::Default,
        },
        None => Patched::Default,
    }
}

#[inline]
pub fn read_bool(r: &mut Reader<'_>) -> Option<bool> {
    r.u8().ok().map(|b| b != 0)
}

/// `SoundEvent.STREAM_CODEC` (a holder: registry id + 1, or 0 and the inline event).
pub fn read_sound(r: &mut Reader<'_>) -> Option<Sound> {
    let id = r.varint().ok()?;
    if id == 0 {
        let name = r.string(32767).ok()?.to_owned();
        if read_bool(r)? {
            r.f32().ok()?;
        }
        return Some(Cow::Owned(name));
    }
    let id = u16::try_from(id - 1).ok()?;
    soulshale_data::registry::SOUND_EVENT
        .name(id)
        .map(Cow::Borrowed)
}

#[allow(
    clippy::option_option,
    reason = "None: absent; Some(None): present but empty, like Vanilla's optional of an optional"
)]
pub fn read_optional_sound(r: &mut Reader<'_>) -> Option<Option<Sound>> {
    if read_bool(r)? {
        read_sound(r).map(Some)
    } else {
        Some(None)
    }
}

/// What `ByteBufCodecs.holderSet` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HolderSet {
    /// A tag id (without `#`).
    Tag(String),
    /// Registry ids.
    Ids(Vec<u16>),
}

/// `ByteBufCodecs.holderSet`: 0 and a tag id, or the count + 1 and the ids.
pub fn read_holder_set(r: &mut Reader<'_>) -> Option<HolderSet> {
    let n = r.varint().ok()?;
    if n == 0 {
        return Some(HolderSet::Tag(r.string(32767).ok()?.to_owned()));
    }
    let n = usize::try_from(n - 1).ok()?;
    let mut ids = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        ids.push(u16::try_from(r.varint().ok()?).ok()?);
    }
    Some(HolderSet::Ids(ids))
}

/// The consume effects of an item's default component.
pub fn default_effects(effects: &[ConsumeEffectInfo]) -> Vec<ConsumeEffect> {
    effects
        .iter()
        .map(|e| match *e {
            ConsumeEffectInfo::ApplyEffects {
                effects,
                probability,
            } => ConsumeEffect::Apply(
                effects
                    .iter()
                    .filter_map(|i| {
                        Some(EffectInstance::with_flags(
                            MobEffect::by_name(i.id)?,
                            i.duration,
                            i.amplifier,
                            i.ambient,
                            i.show_particles,
                            i.show_icon,
                        ))
                    })
                    .collect(),
                probability,
            ),
            ConsumeEffectInfo::RemoveEffects(list) => ConsumeEffect::Remove(
                list.iter()
                    .filter_map(|name| MobEffect::by_name(name))
                    .collect(),
            ),
            ConsumeEffectInfo::ClearAllEffects => ConsumeEffect::ClearAll,
            ConsumeEffectInfo::TeleportRandomly(diameter) => {
                ConsumeEffect::Teleport(diameter, true)
            }
            ConsumeEffectInfo::PlaySound(sound) => ConsumeEffect::PlaySound(Cow::Borrowed(sound)),
        })
        .collect()
}

/// The stack's consumable view: 1.21.1 has no `consumable` component; every food (and every
/// item with an eat/drink use animation) has consume behaviour from its defaults.
pub fn consumable<D: TagSource + ?Sized>(
    _data: Option<&D>,
    stack: &ItemStack,
) -> Option<Consumable> {
    if stack.is_empty() {
        return None;
    }
    let c = item::item_id(stack).info().consumable?;
    let mut result = Consumable {
        consume_seconds: c.consume_seconds,
        drink: c.animation == "drink",
        sound: Cow::Borrowed(c.sound),
        has_consume_particles: c.has_consume_particles,
        effects: default_effects(c.on_consume_effects),
    };
    if item::item_id(stack).info().food.is_some()
        && let Some(food) = food(stack)
    {
        result.consume_seconds = food.eat_seconds;
    }
    Some(result)
}

/// Whether the stack is consumable (has food or an eat/drink use animation in 1.21.1).
pub fn is_consumable(stack: &ItemStack) -> bool {
    !stack.is_empty() && item::item_id(stack).info().consumable.is_some()
}

/// The stack's `food` component (1.21.1 `FoodProperties.DIRECT_STREAM_CODEC`), patched or
/// the item's default.
pub fn food(stack: &ItemStack) -> Option<FoodProperties> {
    if stack.is_empty() {
        return None;
    }
    match patched(stack, ids::FOOD) {
        Patched::Value(v) => {
            let mut r = Reader::new(v);
            let nutrition = r.varint().ok()?;
            let saturation = r.f32().ok()?;
            let can_always_eat = read_bool(&mut r)?;
            let eat_seconds = r.f32().ok()?;
            let using_converts_to = if read_bool(&mut r)? {
                Some(ItemStack::decode_template(&mut r).ok()?)
            } else {
                None
            };
            let count = usize::try_from(r.varint().ok()?).ok()?.min(256);
            let mut effects = Vec::with_capacity(count);
            for _ in 0..count {
                let effect = EffectInstance::decode(&mut r)?;
                let probability = r.f32().ok()?;
                effects.push((effect, probability));
            }
            Some(FoodProperties {
                nutrition,
                saturation,
                can_always_eat,
                eat_seconds,
                using_converts_to,
                effects,
            })
        }
        Patched::Removed => None,
        Patched::Default => item::item_id(stack).info().food.map(|f| {
            let using_converts_to = if f.using_converts_to.is_empty() {
                None
            } else {
                soulshale_data::registry::ITEM
                    .id(f.using_converts_to)
                    .map(|id| ItemStack::new(id, 1))
            };
            FoodProperties {
                nutrition: f.nutrition,
                saturation: f.saturation,
                can_always_eat: f.can_always_eat,
                eat_seconds: f.eat_seconds,
                using_converts_to,
                effects: f
                    .effects
                    .iter()
                    .filter_map(|e| {
                        Some((
                            EffectInstance::with_flags(
                                MobEffect::by_name(e.effect.id)?,
                                e.effect.duration,
                                e.effect.amplifier,
                                e.effect.ambient,
                                e.effect.show_particles,
                                e.effect.show_icon,
                            ),
                            e.probability,
                        ))
                    })
                    .collect(),
            }
        }),
    }
}

/// The stack of the `using_converts_to` food field (1.21.1's use remainder).
pub fn use_remainder(stack: &ItemStack) -> Option<ItemStack> {
    if stack.is_empty() {
        return None;
    }
    if stack.component(ids::FOOD).is_some()
        || stack
            .patch()
            .is_some_and(|p| p.is_removed(ids::FOOD))
    {
        return food(stack).and_then(|f| f.using_converts_to);
    }
    let name = item::item_id(stack).info().use_remainder;
    if name.is_empty() {
        return None;
    }
    soulshale_data::registry::ITEM
        .id(name)
        .map(|id| ItemStack::new(id, 1))
}

/// `ItemStack.causeUseVibration`: always true for item use in 1.21.1.
pub fn use_vibrations(stack: &ItemStack) -> bool {
    item::item_id(stack).info().use_vibrations
}

/// The `minecraft:food` component of an item (1.21.1).
#[derive(Clone, Debug, PartialEq)]
pub struct FoodProperties {
    pub nutrition: i32,
    pub saturation: f32,
    pub can_always_eat: bool,
    pub eat_seconds: f32,
    pub using_converts_to: Option<ItemStack>,
    /// `PossibleEffect`s: the effect instance and its probability.
    pub effects: Vec<(EffectInstance, f32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(name: &str) -> ItemStack {
        ItemStack::new(soulshale_data::registry::ITEM.id(name).unwrap_or(0), 1)
    }

    #[test]
    fn defaults_come_from_the_item_data() {
        let game_data: Option<&crate::tags::GameTags> = None;
        let apple = consumable(game_data, &stack("minecraft:apple")).expect("apple");
        assert_eq!(apple.consume_ticks(), 32);
        assert!(!apple.drink && apple.has_consume_particles);
        assert_eq!(apple.sound, "minecraft:entity.generic.eat");
        assert_eq!(
            consumable(game_data, &stack("minecraft:dried_kelp")).map(|c| c.consume_ticks()),
            Some(16)
        );
        let honey = consumable(game_data, &stack("minecraft:honey_bottle")).expect("honey");
        assert_eq!(honey.consume_ticks(), 40);
        assert!(honey.drink);
        assert_eq!(
            consumable(game_data, &stack("minecraft:chorus_fruit")).map(|c| c.effects),
            Some(Vec::new())
        );
        let flesh = food(&stack("minecraft:rotten_flesh")).expect("flesh");
        assert_eq!(flesh.effects.len(), 1);
        assert!((flesh.effects[0].1 - 0.8).abs() < 1e-6);
        assert_eq!(
            use_remainder(&stack("minecraft:mushroom_stew")).map(|s| s.item),
            soulshale_data::registry::ITEM.id("minecraft:bowl")
        );
        assert!(use_remainder(&stack("minecraft:apple")).is_none());
        assert!(food(&stack("minecraft:diamond_sword")).is_none());
        assert!(!is_consumable(&stack("minecraft:stick")));
    }

    #[test]
    fn the_patch_wins() {
        let mut s = stack("minecraft:stick");
        let mut v = Vec::new();
        soulshale_protocol::codec::write_varint(&mut v, 2);
        v.extend_from_slice(&0.5_f32.to_be_bytes());
        v.push(0);
        v.extend_from_slice(&0.5_f32.to_be_bytes());
        v.push(0);
        soulshale_protocol::codec::write_varint(&mut v, 0);
        s.set_component(ids::FOOD, v.into());
        let f = food(&s).expect("patched food");
        assert_eq!(f.nutrition, 2);
        assert!((f.eat_seconds - 0.5).abs() < 1e-6);
        assert!(f.effects.is_empty());
    }
}
