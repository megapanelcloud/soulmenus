//! `/soulmenus open`.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Invocation, scheduler::run_on};

use super::{Asker, EXEMPT, Tree, find_menu, menu_argument, node};
use crate::SoulMenus;
use crate::logic::markup::escape;
use crate::logic::menu::fill_args;
use crate::menus::{self, Opened, Request};
use crate::state::{self, Core};

pub(crate) fn open_tree() -> Tree {
    let run = |this: &SoulMenus, _: &Ctx<'_>, inv: &Invocation<'_>| open(&this.core, inv);
    let args = || Command::argument("arguments", ArgType::GreedyString).executes(run);
    menu_argument().executes(run).then(
        Command::argument("player", ArgType::Player)
            .requires(&node("open.others"))
            .executes(run)
            .then(
                Command::literal("as").requires(&node("open.as")).then(
                    Command::argument("other", ArgType::Player)
                        .executes(run)
                        .then(args()),
                ),
            )
            .then(args()),
    )
}

pub(crate) fn open(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let Some(menu) = find_menu(core, inv) else {
        return Ok(0);
    };
    let named = inv.players("player").first().copied();
    let Some(player) = named.or(asker.0.map(|p| p.uuid())) else {
        asker.configured(core, "players_only", &[]);
        return Ok(0);
    };
    let subject = inv.players("other").first().copied().unwrap_or(player);
    if state::id(subject) != state::id(player)
        && asker.0.is_some()
        && Player::new(subject).has_permission(EXEMPT)?
    {
        let name = Player::new(subject).name()?;
        asker.configured(core, "exempt", &[("player", &name)]);
        return Ok(0);
    }
    let words: Vec<String> = inv
        .string("arguments")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let Some(args) = fill_args(&menu.args, &words) else {
        let names: Vec<String> = menu.args.iter().map(|a| format!("<{}>", a.name)).collect();
        asker.mini(&format!(
            "<red>The menu needs its arguments: <white>/soulmenus open {} \\<player> {}",
            escape(&menu.name),
            escape(&names.join(" "))
        ));
        return Ok(0);
    };
    let other = asker
        .0
        .is_none_or(|p| state::id(p.uuid()) != state::id(player));
    let request = Request {
        player,
        subject,
        menu: Arc::clone(&menu),
        args,
        trusted: other,
        depth: 0,
    };
    let core = Arc::clone(core);
    run_on(Owner::of_entity(player), 0, move |ctx| {
        let opened = menus::open(&core, ctx, request)?;
        let name = Player::new(player).name()?;
        let values = [("menu", menu.name.as_str()), ("player", name.as_str())];
        match opened {
            Opened::Yes if other => asker.configured(&core, "opened", &values),
            Opened::NoPermission => asker.configured(&core, "no_menu_permission", &values),
            // The player got the commands of the requirement.
            Opened::Denied if other => asker.configured(&core, "not_opened", &values),
            _ => {}
        }
        Ok(())
    })?;
    Ok(1)
}
