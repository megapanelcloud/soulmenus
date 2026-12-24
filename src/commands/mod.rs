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
use crate::logic::lang;
use crate::logic::markup::{escape, quote};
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

/// The subcommands: permission below [`ROOT`] and what a click on the help types.
const HELP: &[(&str, &str)] = &[
    ("open", "open "),
    ("open.as", "open "),
    ("list", "list"),
    ("refresh", "refresh "),
    ("reload", "reload"),
    ("meta", "meta "),
    ("execute", "execute "),
];

/// Registers the permissions. Done in `load`, as the commands.
pub fn permissions(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    load.permission(ROOT, PermissionDefault::Op)?;
    for (node, _) in HELP {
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
        .executes(|this: &SoulMenus, _, inv| help(&this.core, inv))
        .then(Command::literal("help").executes(|this: &SoulMenus, _, inv| help(&this.core, inv)))
        .then(sub("open").then(open_tree()))
        .then(
            sub("list")
                .executes(|this, _, inv| list(&this.core, inv))
                .then(
                    Command::argument("page", ArgType::Word)
                        .suggests(|this: &SoulMenus, _, request| {
                            Ok(page_suggestions(&this.core, request.remaining()))
                        })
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

fn page_suggestions(core: &Core, typed: &str) -> Vec<String> {
    let pages = list::pages(core.menus.get().len(), core.settings.get().page_size);
    (1..=pages)
        .map(|p| p.to_string())
        .chain(["all".to_owned()])
        .filter(|p| p.starts_with(typed))
        .collect()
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

fn help(core: &Core, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let language = asker.language(core);
    let text = |key: &str| lang::text(&language, key);
    asker.mini(&lang::fill(text("help.title"), &[("version", VERSION)]));
    for (name, typed) in HELP {
        if !asker.may(&node(name)) {
            continue;
        }
        let usage = lang::text(&language, &format!("help.{name}.usage"));
        let about = lang::text(&language, &format!("help.{name}.about"));
        asker.mini(&format!(
            "<click:suggest_command:'/soulmenus {typed}'><hover:show_text:'{}'><gold>/soulmenus {}</gold> <gray>{}</gray></hover></click>",
            quote(text("help.click")),
            escape(usage),
            escape(about)
        ));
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
