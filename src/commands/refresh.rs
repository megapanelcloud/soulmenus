//! `/soulmenus refresh`.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Invocation, scheduler::run_on};

use super::{Asker, find_menu};
use crate::logic::markup::escape;
use crate::menus;
use crate::state::Core;

pub(crate) fn refresh(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let Some(menu) = find_menu(core, inv) else {
        return Ok(0);
    };
    let mut count = 0;
    for session in core.sessions() {
        if session.menu.name != menu.name {
            continue;
        }
        let shared = Arc::clone(core);
        let task = run_on(Owner::of_entity(session.player), 0, move |ctx| {
            menus::refresh(&shared, ctx, &session, false)
        });
        count += i32::from(task.is_ok());
    }
    Asker::of(inv).mini(&format!(
        "<gray>Refreshed <white>{}</white> for {count} players.",
        escape(&menu.name)
    ));
    Ok(count)
}
