//! Closes menus and takes back what got out of them.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::scheduler::run_on;
use soulshale_plugin::{Ctx, DataHolder, Owner, Player, Result, Uuid, raw};

use super::build::nothing;
use super::render::MARK;
use crate::check::{holder_of, inventory};
use crate::run::run;
use crate::state::{Core, Session};

/// `[close]`: runs the menu's close commands and closes the window.
pub fn close(core: &Arc<Core>, ctx: &Ctx<'_>, player: Uuid, depth: u8) -> Result<()> {
    // Ended first, so that a `[close]` of the close commands finds nothing to close.
    let Some(session) = core.end(player, |_| true) else {
        return Ok(());
    };
    // Cleared first: a close command may open another window, which hands the items in this
    // one to the player.
    if session.menu.kind.gives_back {
        clear(ctx, &session);
    }
    run(core, ctx, &session, &session.menu.close, depth);
    ctx.player(player).menu().close()?;
    sweep_later(player);
    Ok(())
}

/// Closes a menu without its close commands, when the plugin stops.
pub fn shut(core: &Core, ctx: &Ctx<'_>, session: &Session) -> Result<()> {
    core.end(session.player, |s| s.id == session.id);
    if session.menu.kind.gives_back {
        clear(ctx, session);
    }
    ctx.player(session.player).menu().close()?;
    sweep(ctx, session.player);
    Ok(())
}

/// Closes the menus that were loaded again or are gone: an open one keeps the old commands.
pub fn shut_outdated(core: &Arc<Core>) {
    for session in core.sessions() {
        let current = core.menu(&session.menu.name);
        if current.is_some_and(|menu| Arc::ptr_eq(&menu, &session.menu)) {
            continue;
        }
        let core = Arc::clone(core);
        let scheduled = run_on(Owner::of_entity(session.player), 0, move |ctx| {
            if core
                .session(session.player)
                .is_some_and(|s| s.id == session.id)
            {
                shut(&core, ctx, &session)?;
            }
            Ok(())
        });
        if let Err(e) = scheduled {
            soulshale_plugin::warn!("cannot close an outdated menu: {e}");
        }
    }
}

/// Empties a window whose items the server would hand to the player.
fn clear(ctx: &Ctx<'_>, session: &Session) {
    let menu = ctx.player(session.player).menu();
    for slot in 0..session.menu.kind.size {
        if let Ok(slot) = u32::try_from(slot) {
            let _ = menu.set_slot(slot, &nothing());
        }
    }
}

/// The window of a player closed, by whomever.
pub fn on_close(core: &Core, ctx: &Ctx<'_>, player: Uuid, container: u32) {
    let ended = core.end(player, |s| s.container.load(Ordering::Relaxed) == container);
    if let Some(session) = ended {
        core.debug(|| format!("{} closed {}", session.player_name, session.menu.name));
        if session.menu.kind.gives_back {
            clear(ctx, &session);
        }
        sweep_later(player);
    }
}

fn sweep_later(player: Uuid) {
    let _ = run_on(Owner::of_entity(player), 1, move |ctx| {
        sweep(ctx, player);
        Ok(())
    });
}

/// Takes items of menus out of a player's inventory. None should ever get there.
pub fn sweep(ctx: &Ctx<'_>, player: Uuid) {
    let Some(stacks) = inventory(ctx, player) else {
        return;
    };
    for (slot, stack) in (0..).zip(&stacks) {
        if stack.count().unwrap_or(0) > 0 && stack.has_data(MARK).unwrap_or(false) {
            let empty = [soulshale_plugin::abi::item_stack::EMPTY];
            let done = raw::inventories::set_slots(ctx, &holder_of(player), slot, &empty);
            soulshale_plugin::warn!(
                "took an item of a menu out of slot {slot} of {}{}",
                Player::new(player).name().unwrap_or_default(),
                done.err()
                    .map_or(String::new(), |e| format!(", which failed: {e}"))
            );
        }
    }
}
