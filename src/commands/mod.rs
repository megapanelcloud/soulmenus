//! `/soulmenus` and its permissions.
//!
//! Every subcommand has a permission of its own next to the one of `/soulmenus` itself; all
//! are for operators unless a permission plugin says otherwise. The console may do everything.

mod asker;
mod execute;
mod list;
pub(crate) mod menu_commands;
mod meta;
mod open;
mod refresh;
mod reload;

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Invocation};

use crate::SoulMenus;
use crate::logic::markup::escape;
use crate::logic::menu::Menu;
use crate::state::Core;
use asker::Asker;
use execute::execute;
use list::list;
use meta::meta_tree;
use open::open_tree;
use refresh::refresh;
use reload::reload;

pub(crate) type Tree = Command<SoulMenus, Concurrent>;

pub(crate) const ROOT: &str = "soulmenus.command";

/// Players with it cannot be the `as` of others.
pub(crate) const EXEMPT: &str = "soulmenus.placeholders.exempt";

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The subcommands: permission below [`ROOT`], usage and what it does.
const HELP: &[(&str, &str, &str)] = &[
    ("open", "open <menu> [player] [arguments]", "opens a menu"),
    (
        "open.as",
        "open <menu> <player> as <other> [arguments]",
        "opens it with the placeholders of another player",
    ),
    ("list", "list [page]", "lists the menus"),
    (
        "refresh",
        "refresh <menu>",
        "refreshes it for everybody who has it open",
    ),
    (
        "reload",
        "reload [menu]",
        "reads the config and the menus again",
    ),
    (
        "meta",
        "meta <player> list|show|set|add|subtract|switch|remove …",
        "shows and changes the values of a player",
    ),
    (
        "execute",
        "execute <player> <action>",
        "runs an action such as [message] Hi",
    ),
];

/// Registers the permissions. Done in `load`, as the commands.
pub fn permissions(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    load.permission(ROOT, PermissionDefault::Op)?;
    for (node, ..) in HELP {
        load.permission(&format!("{ROOT}.{node}"), PermissionDefault::Op)?;
    }
    load.permission(&format!("{ROOT}.open.others"), PermissionDefault::Op)?;
    load.permission("soulmenus.bypass.open", PermissionDefault::Op)?;
    load.permission(EXEMPT, PermissionDefault::False)
}

pub fn register(load: &mut Load<SoulMenus, Concurrent>, core: &Core) -> Result<()> {
    load.command(tree("soulmenus"))?;
    for alias in &core.settings.get().aliases {
        if let Err(e) = load.command(tree(alias)) {
            soulshale_plugin::warn!("commands.aliases: /{alias} is not available: {e}");
        }
    }
    Ok(())
}

fn node(name: &str) -> String {
    format!("{ROOT}.{name}")
}

fn tree(name: &str) -> Tree {
    let sub = |name: &str| Command::literal(name).requires(&node(name));
    Command::literal(name)
        .requires(ROOT)
        .executes(|_, _, inv| help(inv))
        .then(Command::literal("help").executes(|_, _, inv| help(inv)))
        .then(sub("open").then(open_tree()))
        .then(
            sub("list")
                .executes(|this, _, inv| list(&this.core, inv))
                .then(
                    Command::argument("page", ArgType::Word)
                        .executes(|this: &SoulMenus, _, inv| list(&this.core, inv)),
                ),
        )
        .then(
            sub("refresh").then(menu_argument().executes(|this, _, inv| refresh(&this.core, inv))),
        )
        .then(
            sub("reload")
                .executes(|this, _, inv| reload(&this.core, inv))
                .then(menu_argument().executes(|this, _, inv| reload(&this.core, inv))),
        )
        .then(sub("meta").then(meta_tree()))
        .then(
            sub("execute").then(
                Command::argument("player", ArgType::Player).then(
                    Command::argument("action", ArgType::GreedyString)
                        .executes(|this: &SoulMenus, ctx, inv| execute(&this.core, ctx, inv)),
                ),
            ),
        )
}

pub(crate) fn menu_argument() -> Tree {
    Command::argument("menu", ArgType::Word).suggests(|this: &SoulMenus, _, request| {
        let typed = request.remaining().to_lowercase();
        let menus = this.core.menus.get();
        Ok(menus
            .values()
            .map(|m| m.name.clone())
            .filter(|name| name.to_lowercase().starts_with(&typed))
            .collect())
    })
}

fn help(inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    asker.mini(&format!("<gold>SoulMenus</gold> <gray>{VERSION}"));
    for (name, usage, what) in HELP {
        if asker.may(&node(name)) {
            asker.mini(&format!(
                "<yellow>/soulmenus {}</yellow> <gray>{what}",
                escape(usage)
            ));
        }
    }
    Ok(1)
}

/// The menu named in the command; the asker is told when there is none.
pub(crate) fn find_menu(core: &Core, inv: &Invocation<'_>) -> Option<Arc<Menu>> {
    let name = inv.string("menu")?;
    let menu = core.menu(name);
    if menu.is_none() {
        Asker::of(inv).configured(core, "unknown_menu", &[("menu", name)]);
    }
    menu
}
