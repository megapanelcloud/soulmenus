//! Actions with a delay.

use std::sync::Arc;

use soulshale_plugin::Owner;
use soulshale_plugin::scheduler::run_on;

use super::{not_scheduled, run};
use crate::logic::actions::Step;
use crate::state::{Core, Session};

/// Runs steps after a delay. When none of them needs the player, they run even if they left.
pub(crate) fn later(core: &Arc<Core>, session: &Arc<Session>, steps: Vec<Step>, ticks: u64) {
    let owner = if steps.iter().any(|step| step.action.needs_player()) {
        Owner::of_entity(session.player)
    } else {
        Owner::Global
    };
    let (core, session) = (Arc::clone(core), Arc::clone(session));
    let scheduled = run_on(owner, ticks, move |ctx| {
        run(&core, ctx, &session, &steps, 0);
        Ok(())
    });
    if let Err(e) = scheduled {
        not_scheduled(&e);
    }
}
