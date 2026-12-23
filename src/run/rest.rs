//! The part of a list that waits for a console command.

use std::sync::Arc;

use soulshale_plugin::scheduler::run_on;
use soulshale_plugin::{Ctx, Owner};

use super::{anywhere, run};
use crate::logic::actions::{Action, Step};
use crate::state::{Core, Session};

/// The part of a list that waits for a console command. When the player leaves before it runs,
/// its console commands run nevertheless, up to the first command of the player that did not.
pub(crate) struct Rest {
    pub(super) core: Arc<Core>,
    pub(super) session: Arc<Session>,
    pub(super) actions: Vec<Action>,
    pub(super) depth: u8,
}

impl Rest {
    pub(super) fn after_console(self) {
        // Console commands run at the start of a global phase, tasks after them.
        let scheduled = run_on(Owner::Global, 1, move |_| {
            let owner = Owner::of_entity(self.session.player);
            run_on(owner, 0, move |ctx| {
                self.run(ctx);
                Ok(())
            })
            .map(drop)
        });
        // Refused: the task was dropped, which ran what does not need the player.
        drop(scheduled);
    }

    fn run(mut self, ctx: &Ctx<'_>) {
        let steps: Vec<Step> = std::mem::take(&mut self.actions)
            .into_iter()
            .map(|action| Step {
                action,
                delay: None,
                chance: None,
            })
            .collect();
        run(&self.core, ctx, &self.session, &steps, self.depth);
    }
}

impl Drop for Rest {
    fn drop(&mut self) {
        for action in std::mem::take(&mut self.actions) {
            // The player's own command did not run, so nothing that may depend on it does.
            if action.needs_player() && action.holds_back() {
                break;
            }
            if !action.needs_player() {
                let _ = anywhere(&self.core, &self.session, &action);
            }
        }
    }
}
