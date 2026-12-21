//! The kinds of container menus (`MenuType`): their slots, titles and wire ids.

use crate::recipe::CookingKind;
use soulshale_data::names;

pub use crate::state::menu::container::kind::MenuKind;

impl MenuKind {
    /// The `minecraft:menu` registry id.
    pub fn type_id(self) -> i32 {
        if let MenuKind::Mount { .. } = self {
            return -1;
        }
        soulshale_data::registry::MENU
            .id(self.name())
            .map_or(0, i32::from)
    }

    /// The `minecraft:menu` key (`minecraft:mount` for mount inventories, which have none).
    pub fn name(self) -> &'static str {
        match self {
            MenuKind::Generic { rows } => match rows {
                1 => crate::compat::menu::GENERIC_9X1,
                2 => crate::compat::menu::GENERIC_9X2,
                3 => crate::compat::menu::GENERIC_9X3,
                4 => crate::compat::menu::GENERIC_9X4,
                5 => crate::compat::menu::GENERIC_9X5,
                _ => crate::compat::menu::GENERIC_9X6,
            },
            MenuKind::Jukebox => crate::compat::menu::JUKEBOX,
            MenuKind::Dispenser => crate::compat::menu::GENERIC_3X3,
            MenuKind::Hopper => crate::compat::menu::HOPPER,
            MenuKind::ShulkerBox => crate::compat::menu::SHULKER_BOX,
            MenuKind::Crafting => crate::compat::menu::CRAFTING,
            MenuKind::Furnace(CookingKind::Blasting) => crate::compat::menu::BLAST_FURNACE,
            MenuKind::Furnace(CookingKind::Smoking) => crate::compat::menu::SMOKER,
            MenuKind::Furnace(_) => crate::compat::menu::FURNACE,
            MenuKind::Stonecutter => crate::compat::menu::STONECUTTER,
            MenuKind::Anvil => crate::compat::menu::ANVIL,
            MenuKind::Grindstone => crate::compat::menu::GRINDSTONE,
            MenuKind::Smithing => crate::compat::menu::SMITHING,
            MenuKind::BrewingStand => crate::compat::menu::BREWING_STAND,
            MenuKind::Enchantment => crate::compat::menu::ENCHANTMENT,
            MenuKind::Loom => crate::compat::menu::LOOM,
            MenuKind::CartographyTable => crate::compat::menu::CARTOGRAPHY_TABLE,
            MenuKind::Crafter => crate::compat::menu::CRAFTER_3X3,
            MenuKind::Lectern => crate::compat::menu::LECTERN,
            MenuKind::Beacon => crate::compat::menu::BEACON,
            MenuKind::Merchant => crate::compat::menu::MERCHANT,
            MenuKind::Mount { .. } => "minecraft:mount",
        }
    }

    /// Slots before the player's inventory.
    pub fn container_slots(self) -> usize {
        match self {
            MenuKind::Generic { rows } => usize::from(rows) * 9,
            MenuKind::Jukebox => 27,
            MenuKind::Dispenser => 9,
            MenuKind::Hopper => 5,
            MenuKind::ShulkerBox => 27,
            MenuKind::Crafting => 10,
            MenuKind::Furnace(_) | MenuKind::Anvil | MenuKind::Grindstone => 3,
            MenuKind::Merchant => 3,
            MenuKind::Stonecutter | MenuKind::Enchantment => 2,
            MenuKind::Smithing | MenuKind::Loom => 4,
            MenuKind::BrewingStand => 5,
            MenuKind::CartographyTable => 3,
            MenuKind::Crafter => 9,
            MenuKind::Lectern | MenuKind::Beacon => 1,
            MenuKind::Mount { columns } => 2 + usize::from(columns) * 3,
        }
    }

    /// Whether the menu's own slots are a workstation's inputs and result.
    pub fn is_workstation(self) -> bool {
        matches!(
            self,
            MenuKind::Stonecutter
                | MenuKind::Anvil
                | MenuKind::Grindstone
                | MenuKind::Smithing
                | MenuKind::Enchantment
                | MenuKind::Loom
                | MenuKind::CartographyTable
        )
    }

    /// Number of data slots.
    pub fn data_count(self) -> usize {
        match self {
            MenuKind::Furnace(_) | MenuKind::BrewingStand => 4,
            MenuKind::Stonecutter
            | MenuKind::Anvil
            | MenuKind::Smithing
            | MenuKind::Loom
            | MenuKind::Lectern
            | MenuKind::Jukebox => 1,
            MenuKind::Enchantment | MenuKind::Crafter => 10,
            MenuKind::Beacon => 3,
            _ => 0,
        }
    }
}
