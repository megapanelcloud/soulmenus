//! Menus on the screen: opening, refreshing, clicking and closing them.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use soulshale_plugin::scheduler::{every, run_on};
use soulshale_plugin::{Ctx, DataHolder, ItemStack, Owner, Player, Result, Text, Uuid, raw};

use crate::check::{self, holder_of};
use crate::item::{Rendered, nothing};
use crate::menu::{Click, Menu, fill_args};
use crate::meta;
use crate::run::{as_player, run};
use crate::settings::message;
use crate::state::{Core, Session, View, lock};
use crate::viewer::{Viewer, Wears};

/// The mark on every item of a menu. One that got out of its menu is found by it.
const MARK: &str = "menu_item";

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
            && let Some(text) = message(&core.config, "no_menu_permission", &[])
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
    match meta::read_all(&ctx.player(player).entity()) {
        Ok(values) => core.set_meta(player, values),
        Err(e) => core.debug(|| format!("cannot read the values of a player: {e}")),
    }
}

/// The item each slot shows: the first whose view requirement is met.
fn choose(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    depth: u8,
) -> Vec<Option<usize>> {
    let menu = &session.menu;
    let mut met: Vec<Option<bool>> = vec![None; menu.items.len()];
    let mut shown = |item: usize| {
        if let Some(Some(known)) = met.get(item) {
            return *known;
        }
        let answer = menu.items.get(item).is_some_and(|i| {
            i.view
                .as_ref()
                .is_none_or(|view| check::met(core, ctx, session, view, depth))
        });
        if let Some(slot) = met.get_mut(item) {
            *slot = Some(answer);
        }
        answer
    };
    menu.slots
        .iter()
        .map(|items| items.iter().copied().find(|item| shown(*item)))
        .collect()
}

/// The look of each slot. With `before`, only items with `update` are filled in again.
fn render(
    core: &Core,
    ctx: &Ctx<'_>,
    session: &Session,
    items: &[Option<usize>],
    before: Option<&[Arc<Rendered>]>,
) -> Vec<Arc<Rendered>> {
    let viewer = Viewer::of(session);
    let wears = Wears {
        ctx,
        player: session.player,
    };
    let upright = core.settings.get().upright;
    let empty = Arc::new(Rendered::default());
    let mut done: BTreeMap<usize, Arc<Rendered>> = BTreeMap::new();
    let mut looks = Vec::with_capacity(items.len());
    for (slot, item) in items.iter().enumerate() {
        let look = item.and_then(|at| {
            let item = session.menu.items.get(at)?;
            if let Some(old) = before.and_then(|b| b.get(slot))
                && !item.update
            {
                return Some(Arc::clone(old));
            }
            let look = done
                .entry(at)
                .or_insert_with(|| Arc::new(item.look.render(&viewer, &wears, upright)));
            Some(Arc::clone(look))
        });
        looks.push(look.unwrap_or_else(|| Arc::clone(&empty)));
    }
    looks
}

/// The stacks of the slots, `None` for empty ones.
fn stacks(
    core: &Core,
    session: &Session,
    items: &[Option<usize>],
    looks: &[Arc<Rendered>],
) -> Result<Vec<Option<ItemStack>>> {
    let mut built: BTreeMap<usize, ItemStack> = BTreeMap::new();
    let mut out = Vec::with_capacity(looks.len());
    for (item, look) in items.iter().zip(looks) {
        out.push(match item {
            Some(at) if look.base != crate::item::Base::Nothing => {
                if !built.contains_key(at) {
                    built.insert(*at, build(core, session, *at, look)?);
                }
                built.get(at).map(ItemStack::try_clone).transpose()?
            }
            _ => None,
        });
    }
    Ok(out)
}

fn build(core: &Core, session: &Session, item: usize, look: &Rendered) -> Result<ItemStack> {
    let stack = look.build(|problem| {
        let key = session.menu.items.get(item).map_or("", |i| i.key.as_str());
        let problem = format!("menu {}: items.{key}: {problem}", session.menu.name);
        if core.first_time(&problem) {
            soulshale_plugin::warn!("{problem}");
        }
    })?;
    if stack.count()? > 0 {
        stack.put_data(MARK, true)?;
    }
    Ok(stack)
}

/// Shows what changed: everything, or only the items with `update`.
pub fn refresh(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    only_updates: bool,
) -> Result<()> {
    let old = lock(&session.view).clone();
    let me = ctx.player(session.player);
    let mut view = old.clone();
    if only_updates {
        view.looks = render(core, ctx, session, &old.items, Some(&old.looks));
    } else {
        sync_meta(core, ctx, session.player);
        view.items = choose(core, ctx, session, 0);
        view.looks = render(core, ctx, session, &view.items, None);
        let title = session.menu.title.text(&Viewer::of(session));
        if title.as_str() != old.title {
            title.as_str().clone_into(&mut view.title);
            me.menu().set_title(&title)?;
        }
    }
    // A command of a view requirement may have closed the menu.
    if core
        .session(session.player)
        .is_none_or(|now| now.id != session.id)
    {
        return Ok(());
    }
    let mut changed = false;
    for (slot, (new, before)) in (0..).zip(view.looks.iter().zip(&old.looks)) {
        if new == before {
            continue;
        }
        changed = true;
        let item = usize::try_from(slot)
            .ok()
            .and_then(|s| view.items.get(s).copied().flatten());
        let stack = match item {
            Some(item) if new.base != crate::item::Base::Nothing => {
                build(core, session, item, new)?
            }
            _ => nothing(),
        };
        me.menu().set_slot(slot, &stack)?;
    }
    if changed {
        me.menu().broadcast_changes()?;
    }
    *lock(&session.view) = view;
    Ok(())
}

/// `[close]`: runs the menu's close commands and closes the window.
pub fn close(core: &Arc<Core>, ctx: &Ctx<'_>, player: Uuid, depth: u8) -> Result<()> {
    // Ended first, so that a `[close]` of the close commands finds nothing to close.
    let Some(session) = core.end(player, |_| true) else {
        return Ok(());
    };
    run(core, ctx, &session, &session.menu.close, depth);
    if session.menu.kind.gives_back {
        clear(ctx, &session);
    }
    ctx.player(player).menu().close()?;
    if session.menu.kind.gives_back {
        sweep_later(player);
    }
    Ok(())
}

/// Closes a menu without its close commands, when the plugin stops.
pub fn shut(core: &Core, ctx: &Ctx<'_>, session: &Session) -> Result<()> {
    core.end(session.player, |s| s.id == session.id);
    if session.menu.kind.gives_back {
        clear(ctx, session);
    }
    ctx.player(session.player).menu().close()?;
    sweep(ctx, session.player);
    Ok(())
}

/// Empties a window whose items the server would hand to the player.
fn clear(ctx: &Ctx<'_>, session: &Session) {
    let menu = ctx.player(session.player).menu();
    for slot in 0..session.menu.kind.size {
        if let Ok(slot) = u32::try_from(slot) {
            let _ = menu.set_slot(slot, &nothing());
        }
    }
}

/// The window of a player closed, by whomever.
pub fn on_close(core: &Core, ctx: &Ctx<'_>, player: Uuid, container: u32) {
    let ended = core.end(player, |s| s.container.load(Ordering::Relaxed) == container);
    if let Some(session) = ended {
        core.debug(|| format!("{} closed {}", session.player_name, session.menu.name));
        if session.menu.kind.gives_back {
            clear(ctx, &session);
            sweep_later(player);
        }
    }
}

fn sweep_later(player: Uuid) {
    let _ = run_on(Owner::of_entity(player), 1, move |ctx| {
        sweep(ctx, player);
        Ok(())
    });
}

/// Takes items of menus out of a player's inventory. None should ever get there.
pub fn sweep(ctx: &Ctx<'_>, player: Uuid) {
    let Some(stacks) = check::inventory(ctx, player) else {
        return;
    };
    for (slot, stack) in (0..).zip(&stacks) {
        if stack.count().unwrap_or(0) > 0 && stack.has_data(MARK).unwrap_or(false) {
            let empty = [soulshale_plugin::abi::item_stack::EMPTY];
            let done = raw::inventories::set_slots(ctx, &holder_of(player), slot, &empty);
            soulshale_plugin::warn!(
                "took an item of a menu out of slot {slot} of {}{}",
                Player::new(player).name().unwrap_or_default(),
                done.err()
                    .map_or(String::new(), |e| format!(", which failed: {e}"))
            );
        }
    }
}

/// A click into slot `slot` of a session. Returns the item that was clicked if it does
/// something and the player did not click a moment ago.
pub fn clicked_item(
    core: &Core,
    session: &Session,
    slot: i32,
    click: Click,
    now: u64,
) -> Option<usize> {
    let slot = usize::try_from(slot).ok()?;
    let at = lock(&session.view).items.get(slot).copied().flatten()?;
    session.menu.items.get(at)?.clicks.on(click)?;
    let settings = core.settings.get();
    let wait = if click == Click::ShiftLeft {
        settings.shift_cooldown
    } else {
        settings.click_cooldown
    };
    core.may_click(session.player, now, wait).then_some(at)
}

/// Does what a click on an item asks for, if the menu still shows it.
pub fn clicked(core: &Arc<Core>, ctx: &Ctx<'_>, session: &Arc<Session>, item: usize, click: Click) {
    let open = core
        .session(session.player)
        .is_some_and(|s| s.id == session.id);
    if !open || !lock(&session.view).items.contains(&Some(item)) {
        return;
    }
    let Some(on) = session
        .menu
        .items
        .get(item)
        .and_then(|i| i.clicks.on(click))
    else {
        return;
    };
    if let Some(requirement) = &on.requirement
        && !check::met(core, ctx, session, requirement, 0)
    {
        return;
    }
    run(core, ctx, session, &on.commands, 0);
}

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
        return Player::new(player).send(usage(&menu, command, player)?);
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

fn usage(menu: &Menu, command: &str, player: Uuid) -> Result<Text> {
    if let Some(usage) = &menu.usage {
        let name = Player::new(player).name()?;
        return Ok(usage.text(&Viewer {
            subject: player,
            subject_name: &name,
            args: &BTreeMap::new(),
        }));
    }
    let args: Vec<String> = menu.args.iter().map(|a| format!("<{}>", a.name)).collect();
    Ok(Text::legacy(&format!(
        "&cUsage: /{command} {}",
        args.join(" ")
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
