//! `/soulmenus` and its permissions.
//!
//! Every subcommand has a permission of its own next to the one of `/soulmenus` itself; all
//! are for operators unless a permission plugin says otherwise. The console may do everything.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, Invocation, scheduler::run_on};

use crate::actions;
use crate::loader::{self, Report};
use crate::markup::{Markup, escape};
use crate::menu::{Menu, fill_args};
use crate::meta;
use crate::placeholders;
use crate::run::{change_meta, run};
use crate::settings::message;
use crate::state::{Core, Session};
use crate::window::{self, Opened, Request};
use crate::{SoulMenus, state};

type Tree = Command<SoulMenus, Concurrent>;

const ROOT: &str = "soulmenus.command";
/// Players with it cannot be the `as` of others.
const EXEMPT: &str = "soulmenus.placeholders.exempt";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Problems shown to who reloads; the log has all of them.
const SHOWN_PROBLEMS: usize = 8;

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

fn menu_argument() -> Tree {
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

fn open_tree() -> Tree {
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

fn meta_tree() -> Tree {
    let run = |this: &SoulMenus, _: &Ctx<'_>, inv: &Invocation<'_>| change(&this.core, inv);
    Command::argument("player", ArgType::Player)
        .then(Command::literal("list").executes(run))
        .then(
            Command::literal("show")
                .then(Command::argument("key", ArgType::GreedyString).executes(run)),
        )
        .then(
            Command::argument("change", ArgType::GreedyString)
                .suggests(|_, _, request| Ok(meta_suggestions(request.remaining())))
                .executes(run),
        )
}

/// Completes `<action> <key> <type> <value>`; the server replaces the whole text.
fn meta_suggestions(typed: &str) -> Vec<String> {
    let (before, word) = typed.rsplit_once(' ').map_or(("", typed), |(b, w)| (b, w));
    let words: Vec<&str> = before.split_whitespace().collect();
    let choices: &[&str] = match words.as_slice() {
        [] => &["set", "remove", "add", "subtract", "switch"],
        ["set", _] => &meta::Kind::NAMES,
        ["add" | "subtract", _] => &["INTEGER", "LONG", "DOUBLE"],
        ["set", _, kind] if kind.eq_ignore_ascii_case("boolean") => &["true", "false"],
        _ => &[],
    };
    choices
        .iter()
        .filter(|c| c.to_lowercase().starts_with(&word.to_lowercase()))
        .map(|c| {
            if before.is_empty() {
                (*c).to_owned()
            } else {
                format!("{before} {c}")
            }
        })
        .collect()
}

/// Who gets the answer of a command, also when it comes later from another owner.
#[derive(Clone, Copy)]
struct Asker(Option<Player>);

impl Asker {
    fn of(inv: &Invocation<'_>) -> Asker {
        Asker(inv.player().ok())
    }

    fn say(self, text: &Text) {
        match self.0 {
            // They may have left.
            Some(player) => drop(player.send(text.clone())),
            None => soulshale_plugin::info!("{}", crate::markup::words(text)),
        }
    }

    fn mini(self, text: &str) {
        self.say(&Text::mini(text));
    }

    fn configured(self, core: &Core, key: &str, values: &[(&str, &str)]) {
        if let Some(text) = message(&core.config, key, values) {
            self.say(&text);
        }
    }

    fn may(self, node: &str) -> bool {
        self.0
            .is_none_or(|p| p.has_permission(node).unwrap_or(false))
    }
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
fn find_menu(core: &Core, inv: &Invocation<'_>) -> Option<Arc<Menu>> {
    let name = inv.string("menu")?;
    let menu = core.menu(name);
    if menu.is_none() {
        Asker::of(inv).configured(core, "unknown_menu", &[("menu", name)]);
    }
    menu
}

fn open(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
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
        let opened = window::open(&core, ctx, request)?;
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

fn list(core: &Core, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let menus = core.menus.get();
    let size = core.settings.get().page_size;
    let pages = menus.len().div_ceil(size).max(1);
    let page = match inv.string("page") {
        Some("all") => None,
        Some(text) => match text.parse::<usize>() {
            Ok(page) if (1..=pages).contains(&page) => Some(page),
            _ => {
                asker.mini(&format!(
                    "<red>There are the pages 1 to {pages}, and <white>all</white>."
                ));
                return Ok(0);
            }
        },
        None => Some(1),
    };
    let (skip, take) = page.map_or((0, menus.len()), |p| ((p - 1) * size, size));
    let of = page.map_or_else(String::new, |p| format!(", page {p} of {pages}"));
    asker.mini(&format!("<gold>{} menus</gold><gray>{of}", menus.len()));
    for menu in menus.values().skip(skip).take(take) {
        let commands: Vec<String> = menu.commands.iter().map(|c| format!("/{c}")).collect();
        // The name goes into quotes of a tag; file names may have any character.
        let quoted = escape(&menu.name).replace('\'', "\\'");
        asker.mini(&format!(
            "<gray>- <click:suggest_command:'/soulmenus open {quoted}'><yellow>{}</yellow></click> {}",
            escape(&menu.name),
            escape(&commands.join(" "))
        ));
    }
    Ok(1)
}

fn refresh(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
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
            window::refresh(&shared, ctx, &session, false)
        });
        count += i32::from(task.is_ok());
    }
    Asker::of(inv).mini(&format!(
        "<gray>Refreshed <white>{}</white> for {count} players.",
        escape(&menu.name)
    ));
    Ok(count)
}

/// Reads files, so it runs in the background.
fn reload(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let name = inv.string("menu").map(str::to_owned);
    let core = Arc::clone(core);
    soulshale_plugin::scheduler::run_async(move || {
        let report = match &name {
            Some(name) => loader::reload_one(&core, name),
            None => {
                let report = loader::reload(&core);
                if let Err(e) = placeholders::register(&core) {
                    soulshale_plugin::warn!("cannot register the placeholders: {e}");
                }
                Some(report)
            }
        };
        match report {
            Some(report) => reloaded(asker, &report),
            None => {
                let name = name.unwrap_or_default();
                asker.configured(&core, "unknown_menu", &[("menu", &name)]);
            }
        }
    })?;
    Ok(1)
}

fn reloaded(asker: Asker, report: &Report) {
    let count = report.problems.len();
    asker.mini(&format!(
        "<gray>Loaded <white>{}</white> menus{}",
        report.menus,
        match count {
            0 => ".".to_owned(),
            1 => ", <red>with 1 problem:".to_owned(),
            n => format!(", <red>with {n} problems:"),
        }
    ));
    // The console has them in the log.
    if asker.0.is_none() {
        return;
    }
    for problem in report.problems.iter().take(SHOWN_PROBLEMS) {
        asker.mini(&format!("<gray>- <red>{}", escape(problem)));
    }
    if count > SHOWN_PROBLEMS {
        asker.mini(&format!(
            "<gray>and {} more in the log",
            count - SHOWN_PROBLEMS
        ));
    }
}

fn change(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let Some(player) = inv.players("player").first().copied() else {
        return Ok(0);
    };
    let show = inv.string("key").map(str::to_owned);
    let change = inv.string("change").map(str::to_owned);
    let core = Arc::clone(core);
    run_on(Owner::of_entity(player), 0, move |ctx| {
        let name = escape(&Player::new(player).name()?);
        if let Some(change) = change {
            match change_meta(&core, ctx, player, &change) {
                Ok(Some(value)) => asker.mini(&format!(
                    "<gray>The value of <white>{name}</white> is now <white>{}",
                    escape(&value.to_string())
                )),
                Ok(None) => asker.mini(&format!("<gray>Removed the value of <white>{name}")),
                Err(why) => asker.mini(&format!("<red>{}", escape(&why))),
            }
            return Ok(());
        }
        let wanted = show.as_deref().map(meta::key);
        let values = meta::read_all(&ctx.player(player).entity())?;
        let mut found = false;
        for (key, value) in values {
            if wanted.as_ref().is_none_or(|w| w.as_ref() == Some(&key)) {
                found = true;
                asker.mini(&format!(
                    "<gray>{} <yellow>{}</yellow> <white>{}",
                    escape(&key),
                    value.kind().name(),
                    escape(&value.to_string())
                ));
            }
        }
        if !found {
            asker.mini(&format!("<gray><white>{name}</white> has no such value."));
        }
        Ok(())
    })?;
    Ok(1)
}

fn execute(core: &Arc<Core>, _: &Ctx<'_>, inv: &Invocation<'_>) -> Result<i32> {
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
    let empty = Menu::empty("execute", Markup::parse("", crate::markup::Mode::Legacy));
    Ok(Session {
        id: 0,
        player,
        player_name: name.clone(),
        subject: player,
        subject_name: name,
        menu: Arc::new(empty),
        args: std::collections::BTreeMap::new(),
        container: 0.into(),
        view: std::sync::Mutex::new(state::View::default()),
        tasks: std::sync::Mutex::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_changes_of_values() {
        assert_eq!(meta_suggestions("s"), ["set", "subtract", "switch"]);
        assert_eq!(
            meta_suggestions("add coins "),
            ["add coins INTEGER", "add coins LONG", "add coins DOUBLE"]
        );
        assert_eq!(meta_suggestions("set a b"), ["set a BOOLEAN"]);
        assert_eq!(meta_suggestions("set a boolean t"), ["set a boolean true"]);
        assert!(meta_suggestions("switch a ").is_empty());
    }
}
