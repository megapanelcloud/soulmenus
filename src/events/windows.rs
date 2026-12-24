//! What a player can do in a window without a click: enchant, pick a stonecutter or loom
//! recipe, confirm a beacon power. The server would take levels or items of the menu for it.

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Uuid};

use crate::SoulMenus;
use crate::state::Core;

pub(super) fn register(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    // No offers for the items of a menu. `nested`: they are also asked for while the plugin
    // itself fills the window.
    load.on::<event::EnchantPrepare>()
        .priority(Priority::LOWEST)
        .nested()
        .handle(|this, _, e| {
            if in_menu(&this.core, e.player(), "minecraft:enchantment") {
                e.cancel();
            }
            Ok(())
        })?;
    load.on::<event::EnchantItem>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if in_menu(&this.core, e.player(), "minecraft:enchantment") {
                e.cancel();
            }
            Ok(())
        })?;
    load.on::<event::MenuSelect>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if in_menu(&this.core, e.player(), e.menu_type()) {
                e.cancel();
            }
            Ok(())
        })?;
    load.on::<event::BeaconEffect>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if in_menu(&this.core, e.player(), "minecraft:beacon") {
                e.cancel();
            }
            Ok(())
        })?;
    Ok(())
}

/// Whether the player has a menu of this window type open. The type keeps a menu that was
/// left unnoticed from blocking a real block of another kind.
fn in_menu(core: &Core, player: Uuid, menu_type: &str) -> bool {
    core.session(player)
        .is_some_and(|s| s.menu.kind.id == menu_type)
}
