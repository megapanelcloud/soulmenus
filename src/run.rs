//! Carries out the commands of menus.
//!
//! Commands run in the order of the file, with two exceptions. A `<delay=…>` starts to count
//! when the list starts and holds nothing else up. And a console command runs in the server's
//! next global phase, not at once: what shows or uses its outcome waits for it
//! ([`Action::waits_for_console`]).

use std::sync::Arc;

use soulshale_plugin::abi::players::sound_source;
use soulshale_plugin::scheduler::run_on;
use soulshale_plugin::services::Economy;
use soulshale_plugin::{
    Ctx, ErrorCode, Owner, Player, Result, Sender, Text, World, raw, run_console, server,
};

use crate::actions::{Action, Level, Step, To};
use crate::cooldown;
use crate::exp;
use crate::meta::{self, Change};
use crate::state::{Core, Session, id, uuid_text};
use crate::template::Template;
use crate::viewer::Viewer;
use crate::{check, names, window};

/// The most characters of a chat message.
const MAX_CHAT: usize = 256;

/// What the rest of a list does after an action.
enum Then {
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
    for step in steps {
        if let Some(chance) = &step.chance
            && !lucky(&chance.render(&viewer))
        {
            continue;
        }
        let delay = step
            .delay
            .as_ref()
            .map_or(0, |d| d.render(&viewer).trim().parse().unwrap_or(0));
        let action = &step.action;
        if delay > 0 {
            later(core, session, action.clone(), delay);
            continue;
        }
        let queued = !waiting.is_empty() || (console && !matches!(action, Action::Console(_)));
        if queued && action.waits_for_console() {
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

fn report(session: &Session, action: &Action, error: &soulshale_plugin::Error) {
    // The player left in between.
    if error.code() == ErrorCode::NotFound && Player::new(session.player).name().is_err() {
        return;
    }
    soulshale_plugin::warn!("menu {}: {action:?} failed: {error}", session.menu.name);
}

/// The part of a list that waits for a console command. When the player leaves before it runs,
/// its console commands run nevertheless: they may be the second half of something.
struct Rest {
    core: Arc<Core>,
    session: Arc<Session>,
    actions: Vec<Action>,
    depth: u8,
}

impl Rest {
    fn after_console(self) {
        // Console commands run at the start of a global phase, tasks after them.
        let scheduled = run_on(Owner::Global, 1, move |_| {
            let owner = Owner::of_entity(self.session.player);
            run_on(owner, 0, move |ctx| {
                self.run(ctx);
                Ok(())
            })
            .map(drop)
        });
        // Refused: the task was dropped, which ran what does not need the player.
        drop(scheduled);
    }

    fn run(mut self, ctx: &Ctx<'_>) {
        let steps: Vec<Step> = std::mem::take(&mut self.actions)
            .into_iter()
            .map(|action| Step {
                action,
                delay: None,
                chance: None,
            })
            .collect();
        run(&self.core, ctx, &self.session, &steps, self.depth);
    }
}

impl Drop for Rest {
    fn drop(&mut self) {
        for action in std::mem::take(&mut self.actions) {
            if !action.needs_player() {
                let _ = anywhere(&self.core, &self.session, &action);
            }
        }
    }
}

/// Runs one action after a delay. What does not need the player runs even if they left.
fn later(core: &Arc<Core>, session: &Arc<Session>, action: Action, ticks: u64) {
    let owner = if action.needs_player() {
        Owner::of_entity(session.player)
    } else {
        Owner::Global
    };
    let (core, session) = (Arc::clone(core), Arc::clone(session));
    let scheduled = run_on(owner, ticks, move |ctx| {
        let done = if action.needs_player() {
            with_player(&core, ctx, &session, &action, 0)
        } else {
            anywhere(&core, &session, &action)
        };
        if let Err(e) = done {
            report(&session, &action, &e);
        }
        Ok(())
    });
    if let Err(e) = scheduled {
        not_scheduled(&e);
    }
}

fn not_scheduled(error: &soulshale_plugin::Error) {
    if error.code() != ErrorCode::NotFound {
        soulshale_plugin::warn!("cannot schedule a menu command: {error}");
    }
}

fn lucky(chance: &str) -> bool {
    match chance.trim().trim_end_matches('%').parse::<f64>() {
        Ok(chance) => random_percent() < chance,
        // A chance that is no number is none.
        Err(_) => false,
    }
}

/// A random number from 0 to 100, without 100.
fn random_percent() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    // Every `RandomState` has new random keys, which is random enough for chances.
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    f64::from(u32::try_from(hash >> 32).unwrap_or(0)) / (f64::from(u32::MAX) + 1.0) * 100.0
}

/// The actions that work without the player on the server.
fn anywhere(core: &Core, session: &Session, action: &Action) -> Result<Then> {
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
        }
        // The caller asks `needs_player` first.
        _ => {}
    }
    Ok(Then::Continue)
}

fn pay(session: &Session, give: bool, amount: &str) -> Result<Then> {
    let Some(amount) = check::parse_number(amount).filter(|n| *n >= 0.0) else {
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

/// The actions for a player on the server; `ctx` owns the player.
fn with_player(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    action: &Action,
    depth: u8,
) -> Result<Then> {
    let viewer = Viewer::of(session);
    let player = Player::new(session.player);
    match action {
        Action::Player(line) => {
            window::player_command(core, ctx, session.player, &line.render_line(&viewer), depth)?;
        }
        Action::Chat(text) => {
            let text = text.render_line(&viewer);
            if let Some(command) = text.strip_prefix('/') {
                window::player_command(core, ctx, session.player, command, depth)?;
            } else {
                let text: String = text.chars().take(MAX_CHAT).collect();
                raw::players::chat(ctx, session.player, &text)?;
            }
        }
        Action::Message { text, .. } => player.send(text.text(&viewer))?,
        Action::Json { text, .. } => player.send(Text::json(text.render_json(&viewer)))?,
        Action::Bar(text) => player.action_bar(text.text(&viewer))?,
        Action::Open(words) => open(core, session, &viewer, words, depth)?,
        Action::Connect(server) => {
            let server = server.render_line(&viewer);
            player.plugin_message(PROXY, &connect(server.trim()))?;
        }
        Action::Close => window::close(core, ctx, session.player, depth)?,
        Action::Refresh => {
            // The menu that is open now: this may run long after the click.
            if let Some(now) = core.session(session.player) {
                window::refresh(core, ctx, &now, false)?;
            }
        }
        Action::Sound {
            sound,
            volume,
            pitch,
            to,
        } => {
            let number = |t: &Option<Template>| {
                t.as_ref()
                    .and_then(|t| t.render(&viewer).trim().parse::<f32>().ok())
                    .unwrap_or(1.0)
            };
            let sound = sound_name(&sound.render(&viewer));
            play(player, &sound, number(volume), number(pitch), *to)?;
        }
        Action::Exp { give, amount } => {
            let text = amount.render(&viewer);
            let amount = exp::Amount::parse(&text).ok_or_else(|| {
                soulshale_plugin::Error::msg(format!("`{text}` is no amount of experience"))
            })?;
            let me = ctx.player(session.player);
            let (level, progress) = amount.change(
                me.xp_level()?,
                me.xp_progress()?,
                if *give { 1 } else { -1 },
            );
            me.set_xp_level(level)?;
            me.set_xp_progress(progress)?;
        }
        Action::Permission { give, node } => {
            return permission(core, session, *give, node.render_line(&viewer).trim());
        }
        Action::Meta(change) => {
            let change = change.render(&viewer);
            if let Err(why) = change_meta(core, ctx, session.player, &change) {
                soulshale_plugin::warn!("menu {}: [meta] {change}: {why}", session.menu.name);
            }
        }
        Action::Placeholder(text) => drop(text.render(&viewer)),
        // The caller asks `needs_player` first.
        _ => {}
    }
    Ok(Then::Continue)
}

/// Changes a value of a player and gives back the new one.
pub fn change_meta(
    core: &Core,
    ctx: &Ctx<'_>,
    player: soulshale_plugin::Uuid,
    change: &str,
) -> std::result::Result<Option<meta::Value>, String> {
    let (key, change) = Change::parse(change)?;
    let holder = ctx.player(player).entity();
    let now = meta::read(&holder, &key).map_err(|e| e.to_string())?;
    let value = change.apply(now.as_ref())?;
    meta::write(&holder, &key, value.as_ref()).map_err(|e| e.to_string())?;
    core.set_meta(player, meta::read_all(&holder).map_err(|e| e.to_string())?);
    Ok(value)
}

/// `[openmenu] <menu> [arguments]`: the arguments of the current menu are kept, those given
/// replace the ones the new menu has.
fn open(
    core: &Arc<Core>,
    session: &Arc<Session>,
    viewer: &Viewer<'_>,
    words: &[Template],
    depth: u8,
) -> Result<()> {
    let mut words = words.iter().map(|w| w.render(viewer));
    let name = words.next().unwrap_or_default();
    let Some(menu) = core.menu(name.trim()) else {
        soulshale_plugin::warn!("menu {}: there is no menu `{name}`", session.menu.name);
        return Ok(());
    };
    let words: Vec<String> = words.collect();
    let mut args = session.args.clone();
    for (i, arg) in menu.args.iter().enumerate() {
        let value = if i + 1 == menu.args.len() {
            words
                .get(i..)
                .filter(|w| !w.is_empty())
                .map(|w| w.join(" "))
        } else {
            words.get(i).cloned()
        };
        if let Some(value) = value {
            args.insert(arg.name.clone(), value);
        }
    }
    if let Some(missing) = menu.args.iter().find(|a| !args.contains_key(&a.name)) {
        soulshale_plugin::warn!(
            "menu {}: `{name}` is not opened, its argument `{}` is missing",
            session.menu.name,
            missing.name
        );
        return Ok(());
    }
    let request = window::Request {
        player: session.player,
        subject: session.subject,
        menu,
        args,
        trusted: false,
        depth: depth + 1,
    };
    window::open_later(core, request)
}

const PROXY: &str = "bungeecord:main";

/// Asks the proxy to move the player: two strings as Java writes them.
fn connect(server: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for text in ["Connect", server] {
        let len = u16::try_from(text.len()).unwrap_or(0);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(text.as_bytes().get(..usize::from(len)).unwrap_or_default());
    }
    out
}

/// A sound by its id or by its name of Bukkit (`BLOCK_NOTE_BLOCK_PLING`).
fn sound_name(name: &str) -> String {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static BUKKIT: OnceLock<HashMap<String, String>> = OnceLock::new();
    let name = name.trim();
    if name.contains([':', '.']) {
        return names::resource(name);
    }
    let known = BUKKIT.get_or_init(|| {
        soulshale_plugin::registry_entries("minecraft:sound_event")
            .unwrap_or_default()
            .into_iter()
            .map(|sound| (names::sound_index(&sound), sound))
            .collect()
    });
    known
        .get(&name.to_ascii_uppercase())
        .cloned()
        .unwrap_or_else(|| names::resource(name))
}

fn play(player: Player, sound: &str, volume: f32, pitch: f32, to: To) -> Result<()> {
    let at = player.position()?;
    match to {
        To::Player => player.sound(sound, sound_source::MASTER, at.pos, volume, pitch)?,
        // Everybody hears it where they are.
        To::World | To::Everybody => {
            for other in Player::positions()? {
                if to == To::Everybody || World(other.world) == World(at.world) {
                    let _ = Player::new(other.player).sound(
                        sound,
                        sound_source::MASTER,
                        other.pos,
                        volume,
                        pitch,
                    );
                }
            }
        }
    }
    Ok(())
}

/// Permissions belong to the permission plugin, which has commands for them. Without one, the
/// server itself can grant one until the player leaves.
fn permission(core: &Core, session: &Session, give: bool, node: &str) -> Result<Then> {
    let valid = !node.is_empty()
        && node
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-*:".contains(&b));
    if !valid {
        return Err(soulshale_plugin::Error::msg(format!(
            "`{node}` is no permission"
        )));
    }
    let settings = core.settings.get();
    let own = if give {
        &settings.give_command
    } else {
        &settings.take_command
    };
    let has_perms = || {
        soulshale_plugin::plugins()
            .is_ok_and(|list| list.iter().any(|(id, _)| id == "soulshale-perms"))
    };
    let command = if !own.is_empty() {
        own.as_str()
    } else if has_perms() {
        if give {
            "perms user {player} permission set {permission} true"
        } else {
            "perms user {player} permission unset {permission}"
        }
    } else {
        if core.first_time("permissions") {
            soulshale_plugin::warn!(
                "a menu changes permissions, but there is no soulshale-perms and no command in \
                 [permissions] of config.toml: the change lasts until the player leaves"
            );
        }
        raw::commands::grant(session.player, node, give, 0)?;
        return Ok(Then::Continue);
    };
    run_console(
        &command
            .replace("{player}", &session.player_name)
            .replace("{uuid}", &uuid_text(session.player))
            .replace("{permission}", node),
    )?;
    Ok(Then::Console)
}

/// Runs a command line now as the player.
pub fn as_player(ctx: &Ctx<'_>, player: Player, line: &str) -> Result<()> {
    let world = ctx.player(player.uuid()).location()?.world;
    let result = ctx
        .world(world)
        .run_command(Sender::Player(player.uuid()), line)?;
    if result.known == 0 {
        soulshale_plugin::warn!(
            "[player] {line}: the command is unknown or {} may not use it",
            player.name().unwrap_or_default()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances() {
        assert!((0..1000).all(|_| lucky("100") && !lucky("0") && !lucky("x")));
        let hits = (0..4000).filter(|_| lucky("50%")).count();
        assert!((1700..2300).contains(&hits), "{hits}");
    }

    #[test]
    fn the_proxy_message() {
        assert_eq!(connect("hub"), b"\0\x07Connect\0\x03hub");
    }
}
