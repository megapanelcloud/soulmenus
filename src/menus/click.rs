//! Clicks on the items of an open menu.

use std::sync::Arc;

use soulshale_plugin::Ctx;

use crate::check;
use crate::logic::menu::Click;
use crate::run::run;
use crate::state::{Core, Session, lock};

/// A click into slot `slot` of a session. Returns the item that was clicked if it does
/// something and the player did not click a moment ago.
pub fn clicked_item(
    core: &Core,
    session: &Session,
    slot: i32,
    click: Click,
    now: u64,
) -> Option<usize> {
    let slot = usize::try_from(slot).ok()?;
    let at = lock(&session.view).items.get(slot).copied().flatten()?;
    session.menu.items.get(at)?.clicks.on(click)?;
    let settings = core.settings.get();
    let wait = if click == Click::ShiftLeft {
        settings.shift_cooldown
    } else {
        settings.click_cooldown
    };
    core.may_click(session.player, now, wait).then_some(at)
}

/// Does what a click on an item asks for, if the menu still shows it.
pub fn clicked(core: &Arc<Core>, ctx: &Ctx<'_>, session: &Arc<Session>, item: usize, click: Click) {
    let open = core
        .session(session.player)
        .is_some_and(|s| s.id == session.id);
    if !open || !lock(&session.view).items.contains(&Some(item)) {
        return;
    }
    let Some(on) = session
        .menu
        .items
        .get(item)
        .and_then(|i| i.clicks.on(click))
    else {
        return;
    };
    if let Some(requirement) = &on.requirement
        && !check::met(core, ctx, session, requirement, 0)
    {
        return;
    }
    run(core, ctx, session, &on.commands, 0);
}
