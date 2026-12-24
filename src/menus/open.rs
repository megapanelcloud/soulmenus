//! Opens a menu.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use soulshale_plugin::scheduler::{every, run_on};
use soulshale_plugin::{Ctx, Owner, Player, Result, Uuid};

use super::refresh::refresh;
use super::render::{choose, render, stacks};
use super::viewer::Viewer;
use crate::check;
use crate::config::message;
use crate::logic::menu::Menu;
use crate::run::run;
use crate::state::{Core, Session, View, lock};
use crate::storage;

/// How many menus may open each other without a click, through their `open_commands` and
/// `deny_commands`.
const MAX_DEPTH: u8 = 8;

/// A menu to open.
pub struct Request {
    pub player: Uuid,
    /// The player whose placeholders are shown.
    pub subject: Uuid,
    pub menu: Arc<Menu>,
    pub args: BTreeMap<String, String>,
    /// Whether somebody with the right to open menus for others asked for it, which
    /// `open_permission` does not stop.
    pub trusted: bool,
    /// How many menus opened each other before this one.
    pub depth: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Yes,
    /// The player lacks the permission of the menu.
    NoPermission,
    /// A requirement is not met.
    Denied,
}

/// Opens a menu as soon as its player can be changed. The player is told when it may not.
pub fn open_later(core: &Arc<Core>, request: Request) -> Result<()> {
    if request.depth > MAX_DEPTH {
        soulshale_plugin::warn!(
            "menu {}: not opened, the menus open each other in a circle",
            request.menu.name
        );
        return Ok(());
    }
    let core = Arc::clone(core);
    run_on(Owner::of_entity(request.player), 0, move |ctx| {
        let player = Player::new(request.player);
        if open(&core, ctx, request)? == Opened::NoPermission
            && let Some(text) = message(
                &core.config,
                &core.language(player.uuid()),
                "no_menu_permission",
                &[],
            )
        {
            player.send(text)?;
        }
        Ok(())
    })
    .map(drop)
}

/// Opens a menu; `ctx` owns the player.
pub fn open(core: &Arc<Core>, ctx: &Ctx<'_>, request: Request) -> Result<Opened> {
    let Request {
        player,
        subject,
        menu,
        args,
        trusted,
        depth,
    } = request;
    let menu = menu.in_language(&core.language(player));
    let who = Player::new(player);
    if let Some(node) = &menu.permission
        && !trusted
        && !who.has_permission(node)?
    {
        return Ok(Opened::NoPermission);
    }
    let session = Arc::new(Session {
        id: core.next_session(),
        player,
        player_name: who.name()?,
        subject,
        subject_name: Player::new(subject).name()?,
        menu: Arc::clone(&menu),
        args,
        container: 0.into(),
        view: Mutex::default(),
        tasks: Mutex::default(),
    });
    sync_meta(core, ctx, player);
    for requirement in menu.args.iter().filter_map(|a| a.requirement.as_ref()) {
        if !check::met(core, ctx, &session, requirement, depth) {
            return Ok(Opened::Denied);
        }
    }
    if let Some(requirement) = &menu.requirement
        && !(menu.bypass && may_bypass(who, &menu.name))
        && !check::met(core, ctx, &session, requirement, depth)
    {
        return Ok(Opened::Denied);
    }
    run(core, ctx, &session, &menu.open, depth);

    let items = choose(core, ctx, &session, depth);
    let looks = render(core, ctx, &session, &items, None);
    let title = menu.title.text(&Viewer::of(&session));
    let mut window = soulshale_plugin::Menu::new(menu.kind.id, title.clone());
    for (slot, stack) in (0..).zip(stacks(core, &session, &items, &looks)?) {
        if let Some(stack) = stack {
            window = window.set(slot, stack);
        }
    }
    *lock(&session.view) = View {
        items,
        looks,
        title: title.as_str().to_owned(),
    };
    // Opening closes the window before it, whose session ends in `on_close`.
    let container = ctx.player(player).open(&window)?;
    session.container.store(container, Ordering::Relaxed);
    core.begin(&session);
    start_timers(core, &session)?;
    core.debug(|| format!("{} opened {}", session.player_name, menu.name));
    Ok(Opened::Yes)
}

fn may_bypass(player: Player, menu: &str) -> bool {
    [
        "soulmenus.bypass.open".to_owned(),
        format!("soulmenus.bypass.open.{menu}"),
    ]
    .iter()
    .any(|node| player.has_permission(node).unwrap_or(false))
}

fn start_timers(core: &Arc<Core>, session: &Arc<Session>) -> Result<()> {
    for (ticks, only_updates) in [(session.menu.refresh, false), (session.menu.update, true)] {
        let Some(ticks) = ticks else { continue };
        let owner = Owner::of_entity(session.player);
        let (core, player, id) = (Arc::clone(core), session.player, session.id);
        let task = every(owner, ticks, ticks, move |ctx| {
            match core.session(player).filter(|now| now.id == id) {
                Some(now) => refresh(&core, ctx, &now, only_updates),
                None => Ok(()),
            }
        })?;
        lock(&session.tasks).push(task);
    }
    Ok(())
}

/// Copies the values of a player for the placeholders.
pub fn sync_meta(core: &Core, ctx: &Ctx<'_>, player: Uuid) {
    match storage::read_all(&ctx.player(player).entity()) {
        Ok(values) => core.set_meta(player, values),
        Err(e) => core.debug(|| format!("cannot read the values of a player: {e}")),
    }
}
