//! Shows what changed in an open menu.

use std::sync::Arc;

use soulshale_plugin::{Ctx, Result};

use super::build::nothing;
use super::render::{build, choose, render};
use super::sync_meta;
use super::viewer::Viewer;
use crate::logic::items::Base;
use crate::state::{Core, Session, lock};

/// Shows what changed: everything, or only the items with `update`.
pub fn refresh(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    only_updates: bool,
) -> Result<()> {
    let old = lock(&session.view).clone();
    let me = ctx.player(session.player);
    let mut view = old.clone();
    let mut new_title = None;
    if only_updates {
        view.looks = render(core, ctx, session, &old.items, Some(&old.looks));
    } else {
        sync_meta(core, ctx, session.player);
        view.items = choose(core, ctx, session, 0);
        view.looks = render(core, ctx, session, &view.items, None);
        let title = session.menu.title.text(&Viewer::of(session));
        if title.as_str() != old.title {
            title.as_str().clone_into(&mut view.title);
            new_title = Some(title);
        }
    }
    // A command of a view requirement may have closed the menu.
    if core
        .session(session.player)
        .is_none_or(|now| now.id != session.id)
    {
        return Ok(());
    }
    if let Some(title) = new_title {
        me.menu().set_title(&title)?;
    }
    let mut changed = false;
    for (slot, (new, before)) in (0..).zip(view.looks.iter().zip(&old.looks)) {
        if new == before {
            continue;
        }
        changed = true;
        let item = usize::try_from(slot)
            .ok()
            .and_then(|s| view.items.get(s).copied().flatten());
        let stack = match item {
            Some(item) if new.base != Base::Nothing => build(core, session, item, new)?,
            _ => nothing(),
        };
        me.menu().set_slot(slot, &stack)?;
    }
    if changed {
        me.menu().broadcast_changes()?;
    }
    *lock(&session.view) = view;
    Ok(())
}
