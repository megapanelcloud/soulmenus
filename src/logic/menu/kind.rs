//! The window types.

use super::{Kind, MAX_SIZE};

impl Kind {
    /// The kind for an inventory type of Bukkit; `size` counts for chests only.
    pub(super) fn of(name: &str, size: usize) -> Option<Kind> {
        let (id, size, gives_back) = match name {
            "CHEST" => match size.div_ceil(9) {
                0 | 1 => ("minecraft:generic_9x1", 9, false),
                2 => ("minecraft:generic_9x2", 18, false),
                3 => ("minecraft:generic_9x3", 27, false),
                4 => ("minecraft:generic_9x4", 36, false),
                5 => ("minecraft:generic_9x5", 45, false),
                _ => ("minecraft:generic_9x6", MAX_SIZE, false),
            },
            "DISPENSER" | "DROPPER" => ("minecraft:generic_3x3", 9, false),
            "HOPPER" => ("minecraft:hopper", 5, false),
            "SHULKER_BOX" => ("minecraft:shulker_box", 27, false),
            "FURNACE" => ("minecraft:furnace", 3, false),
            "SMOKER" => ("minecraft:smoker", 3, false),
            "BLAST_FURNACE" => ("minecraft:blast_furnace", 3, false),
            "BREWING" => ("minecraft:brewing_stand", 5, false),
            "BEACON" => ("minecraft:beacon", 1, true),
            "ANVIL" => ("minecraft:anvil", 3, true),
            "WORKBENCH" => ("minecraft:crafting", 10, true),
            "ENCHANTING" => ("minecraft:enchantment", 2, true),
            "GRINDSTONE" => ("minecraft:grindstone", 3, true),
            "STONECUTTER" => ("minecraft:stonecutter", 2, true),
            "SMITHING" => ("minecraft:smithing", 4, true),
            "LOOM" => ("minecraft:loom", 4, true),
            "CARTOGRAPHY" => ("minecraft:cartography_table", 3, true),
            _ => return None,
        };
        Some(Kind {
            id,
            size,
            gives_back,
        })
    }
}

pub(crate) const TYPES: &str = "CHEST, DISPENSER, DROPPER, HOPPER, SHULKER_BOX, FURNACE, SMOKER, \
    BLAST_FURNACE, BREWING, BEACON, ANVIL, WORKBENCH, ENCHANTING, GRINDSTONE, STONECUTTER, \
    SMITHING, LOOM, CARTOGRAPHY";
