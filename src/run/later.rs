//! Actions with a delay.

use std::sync::Arc;

use soulshale_plugin::Owner;
use soulshale_plugin::scheduler::run_on;

use super::{anywhere, not_scheduled, report, with_player};
use crate::logic::actions::Action;
use crate::state::{Core, Session};

/// Runs one action after a delay. What does not need the player runs even if they left.
pub(crate) fn later(core: &Arc<Core>, session: &Arc<Session>, action: Action, ticks: u64) {
    let owner = if action.needs_player() {
        Owner::of_entity(session.player)
    } else {
        Owner::Global
    };
    let (core, session) = (Arc::clone(core), Arc::clone(session));
    let scheduled = run_on(owner, ticks, move |ctx| {
        let done = if action.needs_player() {
            with_player(&core, ctx, &session, &action, 0)
        } else {
            anywhere(&core, &session, &action)
        };
        if let Err(e) = done {
            report(&session, &action, &e);
        }
        Ok(())
    });
    if let Err(e) = scheduled {
        not_scheduled(&e);
    }
}
