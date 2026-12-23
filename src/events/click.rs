//! Clicks and drags in open menus.

use std::sync::Arc;

use soulshale_plugin::abi::events::{click, menu_flag};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, scheduler::run_on};

use crate::SoulMenus;
use crate::logic::cooldown;
use crate::logic::menu::Click;
use crate::menus;
use crate::state::{Core, Session};

pub(super) fn register(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    // First of all handlers, so that others see the click is taken.
    load.on::<event::InventoryClick>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            let Some(session) = own_menu(&this.core, e.player(), e.flags(), e.menu_type()) else {
                return Ok(());
            };
            e.cancel();
            let click = match (e.click(), e.button()) {
                (click::PICKUP, 0) => Click::Left,
                (click::PICKUP, _) => Click::Right,
                (click::QUICK_MOVE, 0) => Click::ShiftLeft,
                (click::QUICK_MOVE, _) => Click::ShiftRight,
                (click::CLONE, _) => Click::Middle,
                (click::SWAP | click::THROW, _) => Click::Key,
                _ => return Ok(()),
            };
            let now = cooldown::now();
            if let Some(item) = menus::clicked_item(&this.core, &session, e.slot(), click, now) {
                let core = Arc::clone(&this.core);
                // Not in the event: the server is in the middle of the click.
                run_on(Owner::of_entity(e.player()), 0, move |ctx| {
                    menus::clicked(&core, ctx, &session, item, click);
                    Ok(())
                })?;
            }
            Ok(())
        })?;
    load.on::<event::InventoryDrag>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if own_menu(&this.core, e.player(), e.flags(), e.menu_type()).is_some() {
                e.cancel();
            }
            Ok(())
        })?;
    // The recipe book moves what is in a crafting grid or furnace into the player's inventory,
    // and their own items into the menu, without any click in it.
    load.on::<event::PlayerRecipeBookClick>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if this.core.session(e.player()).is_some() {
                e.cancel();
            }
            Ok(())
        })?;
    Ok(())
}

/// The menu a click belongs to. A player whose window is another one than we think gets rid
/// of the session: it must never block the clicks in other windows.
fn own_menu(core: &Core, player: Uuid, flags: u32, menu_type: &str) -> Option<Arc<Session>> {
    let session = core.session(player)?;
    if flags & menu_flag::PLUGIN != 0 && menu_type == session.menu.kind.id {
        return Some(session);
    }
    core.end(player, |s| s.id == session.id);
    None
}
