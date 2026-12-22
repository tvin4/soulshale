//! Item cool-downs of a player (`ItemCooldowns`, `ServerItemCooldowns`): a cool-down group (the
//! `use_cooldown` group or the item id) cannot be used until its end tick; the client is told
//! when a cool-down starts and ends.

use soulshale_protocol::packets::play::clientbound::Cooldown;

use crate::item::{self, ItemStack};
use crate::sink::PacketSink;

/// `ItemCooldowns`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemCooldowns {
    /// Group, start and end tick, in insertion order.
    entries: Vec<(Box<str>, i32, i32)>,
    tick_count: i32,
}

/// The 1.21.1 item cooldown in seconds (items with a cooldown use it in their `use`).
fn use_cooldown(stack: &ItemStack) -> Option<(f32, Option<String>)> {
    if stack.is_empty() {
        return None;
    }
    let seconds = match item::item_id(stack).name() {
        "minecraft:ender_pearl" | "minecraft:chorus_fruit" => 1.0,
        "minecraft:goat_horn" => 7.0,
        _ => 0.0,
    };
    (seconds > 0.0).then_some((seconds, None))
}

/// `getCooldownGroup`: the `use_cooldown` group, else the item id.
pub fn group(stack: &ItemStack) -> String {
    use_cooldown(stack)
        .and_then(|(_, g)| g)
        .unwrap_or_else(|| item::item_id(stack).name().to_owned())
}

/// 1.21.1 sends cool-downs by item id; a custom group name without an item falls back to air.
fn cooldown_item(group: &str) -> i32 {
    soulshale_data::registry::ITEM
        .id(group)
        .map_or(0, i32::from)
}

/// `UseCooldown.ticks()` of a stack with the `use_cooldown` component.
pub fn use_cooldown_ticks(stack: &ItemStack) -> Option<i32> {
    #[allow(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "Java's primitive cast"
    )]
    use_cooldown(stack).map(|(seconds, _)| (seconds * 20.0) as i32)
}

impl ItemCooldowns {
    /// `isOnCooldown(item)`.
    pub fn is_on_cooldown(&self, stack: &ItemStack) -> bool {
        let group = group(stack);
        self.entries
            .iter()
            .find(|(g, _, _)| **g == *group)
            .is_some_and(|&(_, start, end)| end > start && end > self.tick_count)
    }

    /// `addCooldown(item, time)`.
    pub fn add(&mut self, stack: &ItemStack, ticks: i32, sink: &dyn PacketSink) {
        self.add_group(&group(stack), ticks, sink);
    }

    /// `addCooldown(group, time)`.
    pub fn add_group(&mut self, group: &str, ticks: i32, sink: &dyn PacketSink) {
        let end = self.tick_count.saturating_add(ticks);
        match self.entries.iter_mut().find(|(g, _, _)| **g == *group) {
            Some(e) => {
                e.1 = self.tick_count;
                e.2 = end;
            }
            None => self.entries.push((Box::from(group), self.tick_count, end)),
        }
        sink.send(&Cooldown {
            item: cooldown_item(group),
            duration: ticks,
        });
    }

    /// The ticks left of a group's cool-down (Paper's `getCooldown`), 0 for none.
    pub fn remaining(&self, group: &str) -> i32 {
        self.entries
            .iter()
            .find(|(g, _, _)| **g == *group)
            .map_or(0, |&(_, _, end)| end.saturating_sub(self.tick_count).max(0))
    }

    /// `removeCooldown(group)`: the client is told it ended.
    pub fn remove_group(&mut self, group: &str, sink: &dyn PacketSink) {
        if let Some(at) = self.entries.iter().position(|(g, _, _)| **g == *group) {
            self.entries.remove(at);
            sink.send(&Cooldown {
                item: cooldown_item(group),
                duration: 0,
            });
        }
    }

    /// `UseCooldown.apply`: the cool-down of a used stack's `use_cooldown` component.
    pub fn apply_use_cooldown(&mut self, used: &ItemStack, sink: &dyn PacketSink) {
        if let Some(ticks) = use_cooldown_ticks(used)
            && ticks > 0
        {
            self.add(used, ticks, sink);
        }
    }

    /// `tick()`: ended cool-downs are removed and the client is told.
    pub fn tick(&mut self, sink: &dyn PacketSink) {
        self.tick_count = self.tick_count.wrapping_add(1);
        if self.entries.is_empty() {
            return;
        }
        let now = self.tick_count;
        self.entries.retain(|(group, _, end)| {
            let keep = *end > now;
            if !keep {
                sink.send(&Cooldown {
                    item: cooldown_item(group),
                    duration: 0,
                });
            }
            keep
        });
    }
}
