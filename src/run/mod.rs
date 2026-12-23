//! Carries out the commands of menus.
//!
//! Commands run in the order of the file, with two exceptions. A `<delay=…>` starts to count
//! when the list starts and holds nothing else up, unless its action may be refused or be lost
//! with the player ([`Action::holds_back`]): then the rest of the list waits for it. And a console command runs in the server's
//! next global phase, not at once: what shows or uses its outcome waits for it
//! ([`Action::waits_for_console`]).

mod anywhere;
mod later;
mod open;
mod permission;
mod player;
mod rest;
mod sound;
mod take;
mod values;

use std::sync::Arc;

use soulshale_plugin::{Ctx, ErrorCode, Player};

use crate::logic::actions::{Action, Step, held};
use crate::logic::chance::lucky;
use crate::menus::viewer::Viewer;
use crate::state::{Core, Session};
use anywhere::anywhere;
use later::later;
pub(crate) use player::as_player;
use player::with_player;
use rest::Rest;
pub(crate) use values::change_meta;

/// What the rest of a list does after an action.
pub(crate) enum Then {
    Continue,
    /// The action went to the console.
    Console,
    /// A payment was refused.
    Stop,
}

/// Runs a list of commands for the player of a session. `depth` counts the menus that opened
/// each other without a click.
pub fn run(core: &Arc<Core>, ctx: &Ctx<'_>, session: &Arc<Session>, steps: &[Step], depth: u8) {
    let viewer = Viewer::of(session);
    let mut waiting = Vec::new();
    let mut console = false;
    for (at, step) in steps.iter().enumerate() {
        if let Some(chance) = &step.chance
            && !lucky(&chance.render(&viewer))
        {
            continue;
        }
        let delay_of = |step: &Step| {
            step.delay
                .as_ref()
                .map_or(0, |d| d.render(&viewer).trim().parse().unwrap_or(0))
        };
        let delay = delay_of(step);
        let action = &step.action;
        if delay > 0 {
            let rest = steps.get(at..).unwrap_or_default();
            if action.holds_back() {
                later(core, session, held(rest, delay, delay_of), delay);
                break;
            }
            let alone = held(rest.get(..1).unwrap_or_default(), delay, delay_of);
            later(core, session, alone, delay);
            continue;
        }
        // A console command waits only behind what acts, so that one that takes a price is not
        // later than need be; all else waits for the console to show its outcome.
        let queued = if matches!(action, Action::Console(_)) {
            waiting.iter().any(Action::acts)
        } else {
            (console || !waiting.is_empty()) && action.waits_for_console()
        };
        if queued {
            waiting.push(action.clone());
            continue;
        }
        core.debug(|| format!("{}: {action:?}", session.player_name));
        let done = if action.needs_player() {
            with_player(core, ctx, session, action, depth)
        } else {
            anywhere(core, session, action)
        };
        match done {
            Ok(Then::Continue) => {}
            Ok(Then::Console) => console = true,
            Ok(Then::Stop) => break,
            Err(e) => report(session, action, &e),
        }
    }
    if !waiting.is_empty() {
        Rest {
            core: Arc::clone(core),
            session: Arc::clone(session),
            actions: waiting,
            depth,
        }
        .after_console();
    }
}

pub(crate) fn report(session: &Session, action: &Action, error: &soulshale_plugin::Error) {
    // The player left in between.
    if error.code() == ErrorCode::NotFound && Player::new(session.player).name().is_err() {
        return;
    }
    soulshale_plugin::warn!("menu {}: {action:?} failed: {error}", session.menu.name);
}

pub(crate) fn not_scheduled(error: &soulshale_plugin::Error) {
    if error.code() != ErrorCode::NotFound {
        soulshale_plugin::warn!("cannot schedule a menu command: {error}");
    }
}
