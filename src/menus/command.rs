//! The commands that open menus, typed by players or run by menus.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulshale_plugin::{Ctx, Player, Result, Text, Uuid};

use super::open::{Request, open_later};
use super::viewer::Viewer;
use crate::logic::lang;
use crate::logic::menu::{Menu, fill_args};
use crate::run::as_player;
use crate::state::Core;

/// The menu a command opens.
fn menu_of(core: &Core, command: &str) -> Option<Arc<Menu>> {
    let opens = |menu: &&Arc<Menu>| menu.commands.iter().any(|c| c == command);
    core.menus.get().values().find(opens).cloned()
}

/// Opens the menu of a command, if there is one. `typed` is what stands behind its name.
pub fn open_by_command(
    core: &Arc<Core>,
    player: Uuid,
    command: &str,
    typed: &str,
    depth: u8,
) -> Result<()> {
    let Some(menu) = menu_of(core, command) else {
        return Ok(());
    };
    let words: Vec<String> = typed.split_whitespace().map(str::to_owned).collect();
    let Some(args) = fill_args(&menu.args, &words) else {
        let language = core.language(player);
        let menu = menu.in_language(&language);
        return Player::new(player).send(usage(core, &menu, command, player)?);
    };
    let request = Request {
        player,
        subject: player,
        menu,
        args,
        trusted: false,
        depth,
    };
    open_later(core, request)
}

fn usage(core: &Core, menu: &Menu, command: &str, player: Uuid) -> Result<Text> {
    if let Some(usage) = &menu.usage {
        let name = Player::new(player).name()?;
        return Ok(usage.text(&Viewer {
            subject: player,
            subject_name: &name,
            args: &BTreeMap::new(),
        }));
    }
    let args: Vec<String> = menu.args.iter().map(|a| format!("<{}>", a.name)).collect();
    let line = format!("/{command} {}", args.join(" "));
    Ok(Text::mini(&lang::message(
        None,
        &core.language(player),
        "usage",
        &[("command", &line)],
    )))
}

/// The command at the start of a line and what stands behind it.
fn split_command(line: &str) -> (String, &str) {
    let line = line.trim_start().trim_start_matches('/');
    let (command, typed) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    (command.to_lowercase(), typed.trim())
}

/// A player typed a command. Returns whether it opens a menu and the server is not to look at
/// it. This way a menu also gets a command name that the server or another plugin has.
pub fn typed_command(core: &Arc<Core>, player: Uuid, line: &str) -> Result<bool> {
    let (command, typed) = split_command(line);
    let Some(menu) = menu_of(core, &command) else {
        return Ok(false);
    };
    // To players without its permission a registered command is unknown, as any other.
    if let Some(node) = &menu.permission
        && menu.register
        && !Player::new(player).has_permission(node)?
    {
        return Ok(false);
    }
    open_by_command(core, player, &command, typed, 0)?;
    Ok(true)
}

/// Runs a command as the player. Commands of menus open the menu directly, which counts how
/// deep menus open each other.
pub fn player_command(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    player: Uuid,
    line: &str,
    depth: u8,
) -> Result<()> {
    let (command, typed) = split_command(line);
    if menu_of(core, &command).is_some() {
        open_by_command(core, player, &command, typed, depth + 1)
    } else {
        as_player(ctx, Player::new(player), line)
    }
}
