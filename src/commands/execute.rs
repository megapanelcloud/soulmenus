//! `/soulmenus execute`.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Invocation, scheduler::run_on};

use super::Asker;
use crate::logic::actions;
use crate::logic::markup::{Markup, Mode, escape};
use crate::logic::menu::Menu;
use crate::run::run;
use crate::state::{Core, Session, View};

pub(crate) fn execute(core: &Arc<Core>, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let (Some(player), Some(line)) = (inv.players("player").first().copied(), inv.string("action"))
    else {
        return Ok(0);
    };
    let mode = core.settings.get().text;
    let step = match actions::parse(line, mode) {
        Ok(step) => step,
        Err(why) => {
            asker.mini(&format!("<red>{}", escape(&why)));
            return Ok(0);
        }
    };
    let core = Arc::clone(core);
    run_on(Owner::of_entity(player), 0, move |ctx| {
        let session = match core.session(player) {
            Some(session) => session,
            None => Arc::new(without_menu(player)?),
        };
        run(&core, ctx, &session, &[step], 0);
        asker.mini(&format!(
            "<gray>Ran the action for <white>{}",
            escape(&session.player_name)
        ));
        Ok(())
    })?;
    Ok(1)
}

/// What actions need to know about a player who has no menu open.
fn without_menu(player: Uuid) -> Result<Session> {
    let name = Player::new(player).name()?;
    let empty = Menu::empty("execute", Markup::parse("", Mode::Legacy));
    Ok(Session {
        id: 0,
        player,
        player_name: name.clone(),
        subject: player,
        subject_name: name,
        menu: Arc::new(empty),
        args: std::collections::BTreeMap::new(),
        container: 0.into(),
        view: std::sync::Mutex::new(View::default()),
        tasks: std::sync::Mutex::default(),
    })
}
