//! The actions for a player on the server.

use std::sync::Arc;

use soulshale_plugin::{Ctx, Player, Result, Sender, Text, raw};

use super::Then;
use super::open::open;
use super::permission::permission;
use super::sound::{play, sound_name};
use super::take::take_item;
use super::values::change_meta;
use crate::logic::actions::Action;
use crate::logic::exp;
use crate::logic::proxy::connect;
use crate::logic::template::Template;
use crate::menus::viewer::Viewer;
use crate::menus::{self, player_command};
use crate::state::{Core, Session};

/// The most characters of a chat message.
const MAX_CHAT: usize = 256;

const PROXY: &str = "bungeecord:main";

/// The actions for a player on the server; `ctx` owns the player.
pub(crate) fn with_player(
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
            player_command(core, ctx, session.player, &line.render_line(&viewer), depth)?;
        }
        Action::Chat(text) => {
            let text = text.render_line(&viewer);
            if let Some(command) = text.strip_prefix('/') {
                player_command(core, ctx, session.player, command, depth)?;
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
        Action::Close => menus::close(core, ctx, session.player, depth)?,
        Action::Refresh => {
            // The menu that is open now: this may run long after the click.
            if let Some(now) = core.session(session.player) {
                menus::refresh(core, ctx, &now, false)?;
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
        Action::TakeItem(material, amount) => {
            let material = material.render(&viewer);
            let amount = amount.render(&viewer);
            return Ok(take_item(core, ctx, session, &material, &amount));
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
