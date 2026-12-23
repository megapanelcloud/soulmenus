//! The actions that work without the player on the server.

use std::sync::Arc;

use soulshale_plugin::services::Economy;
use soulshale_plugin::{Result, Text, run_console, server};

use super::Then;
use crate::logic::actions::{Action, Level};
use crate::logic::cooldown;
use crate::logic::numbers::parse_number;
use crate::menus::viewer::Viewer;
use crate::state::{Core, Session, id};
use crate::storage::save_cooldowns_soon;

/// The actions that work without the player on the server.
pub(crate) fn anywhere(core: &Arc<Core>, session: &Session, action: &Action) -> Result<Then> {
    let viewer = Viewer::of(session);
    match action {
        Action::Console(line) => {
            run_console(&line.render_line(&viewer))?;
            return Ok(Then::Console);
        }
        Action::Message { text, .. } => server::broadcast(text.text(&viewer))?,
        Action::Json { text, .. } => server::broadcast(Text::json(text.render_json(&viewer)))?,
        Action::Log(level, text) => {
            let text = text.render_line(&viewer);
            match level {
                Level::Info => soulshale_plugin::info!("{text}"),
                Level::Warning => soulshale_plugin::warn!("{text}"),
                Level::Error => soulshale_plugin::error!("{text}"),
            }
        }
        Action::Money { give, amount } => return pay(session, *give, &amount.render(&viewer)),
        Action::Cooldown(name, duration) => {
            let duration = duration.render(&viewer);
            let Some(millis) = cooldown::parse_duration(&duration) else {
                return Err(soulshale_plugin::Error::msg(format!(
                    "`{duration}` is no duration"
                )));
            };
            let most = core.settings.get().max_cooldown.unwrap_or(u64::MAX);
            core.cooldowns.set(
                id(session.player),
                name.render(&viewer).trim(),
                millis.min(most),
                cooldown::now(),
            );
            save_cooldowns_soon(core);
        }
        // The caller asks `needs_player` first.
        _ => {}
    }
    Ok(Then::Continue)
}

fn pay(session: &Session, give: bool, amount: &str) -> Result<Then> {
    let Some(amount) = parse_number(amount).filter(|n| *n >= 0.0) else {
        soulshale_plugin::warn!(
            "menu {}: `{amount}` is no amount of money; the commands after it do not run",
            session.menu.name
        );
        return Ok(Then::Stop);
    };
    if amount == 0.0 {
        return Ok(Then::Continue);
    }
    let outcome = if give {
        Economy::deposit(session.player, "", amount)
    } else {
        Economy::withdraw(session.player, "", amount)
    };
    match outcome {
        Ok(outcome) if outcome.is_done() => Ok(Then::Continue),
        // Without this, the rest of the list would hand out what was not paid for.
        Ok(outcome) => {
            soulshale_plugin::warn!(
                "menu {}: the economy refused {amount} of {} ({:?}); the commands after it do not run",
                session.menu.name,
                session.player_name,
                outcome.refused
            );
            Ok(Then::Stop)
        }
        Err(e) => {
            soulshale_plugin::warn!(
                "menu {}: the payment of {} failed: {e}; the commands after it do not run",
                session.menu.name,
                session.player_name
            );
            Ok(Then::Stop)
        }
    }
}
