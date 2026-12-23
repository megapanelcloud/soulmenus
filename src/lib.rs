//! SoulMenus: GUI menus from YAML files, a native Soulshale plugin that reads the menu files
//! of DeluxeMenus.
//!
//! How it fits together:
//!
//! * [`menu`], [`item`], [`requirement`] and [`actions`] read the files into plain data, on top
//!   of [`yaml`], [`template`] (placeholders), [`markup`] (formatting) and [`expr`];
//! * [`window`] opens and refreshes menus, [`check`] answers requirements, [`run`] carries out
//!   actions: these talk to the server;
//! * [`loader`] reads the menu folder and keeps the commands of the menus up to date,
//!   [`commands`] is `/soulmenus`, [`placeholders`] answers `%soulmenus_…%`;
//! * [`state`] holds what all of them share.
//!
//! Handlers run on the owner of their subject and on many threads at once. No lock is held
//! during a call to the server, and what changes a player runs as a task on the player's owner.

mod actions;
mod check;
mod commands;
mod cooldown;
#[cfg(test)]
mod docs;
mod exp;
mod expr;
mod ffi;
mod item;
mod loader;
mod markup;
mod menu;
mod meta;
mod names;
mod placeholders;
mod requirement;
mod run;
mod settings;
mod snbt;
mod state;
mod template;
mod viewer;
mod window;
mod yaml;

use std::sync::Arc;

use soulshale_plugin::abi::events::{click, menu_flag};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, ConcurrentPlugin, scheduler::run_on};

use crate::menu::Click;
use crate::settings::Settings;
use crate::state::{Core, Session};

pub struct SoulMenus {
    core: Arc<Core>,
}

impl ConcurrentPlugin for SoulMenus {
    /// Open menus must close before the plugin stops: without it nobody would keep players
    /// from taking the items. That needs the worlds of all players.
    const EXCLUSIVE_LIFECYCLE: bool = true;

    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(settings::DEFAULTS)?;
        let mut problems = Vec::new();
        let settings = Settings::read(&config, &mut problems);
        for problem in problems {
            soulshale_plugin::warn!("config.toml: {problem}");
        }
        let core = Arc::new(Core::new(config, settings));
        load.channel("bungeecord:main")?;
        events(load)?;
        commands::permissions(load)?;
        commands::register(load, &core)?;
        Ok(SoulMenus { core })
    }

    fn enable(&self, ctx: &Ctx<'_>) -> Result<()> {
        let core = Arc::clone(&self.core);
        ffi::on_command(Some(Box::new(move |player, name, typed| match player {
            Some(player) => {
                if let Err(e) = window::open_by_command(&core, player, name, typed, 0) {
                    soulshale_plugin::warn!("/{name}: {e}");
                }
            }
            None => soulshale_plugin::info!(
                "only players can open menus; use /soulmenus open <menu> <player>"
            ),
        })));
        match loader::menu_folder().map(|folder| loader::write_examples(&folder)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => soulshale_plugin::warn!("cannot write the example menus: {e}"),
            Err(e) => soulshale_plugin::warn!("there is no folder for menus: {e}"),
        }
        let report = loader::reload(&self.core);
        placeholders::register(&self.core)?;
        self.load_cooldowns();
        for player in Player::online()? {
            window::sync_meta(&self.core, ctx, player.uuid());
        }
        soulshale_plugin::info!("{} menus loaded", report.menus);
        Ok(())
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        for session in self.core.sessions() {
            if let Err(e) = window::shut(&self.core, ctx, &session) {
                soulshale_plugin::warn!("cannot close the menu of {}: {e}", session.player_name);
            }
        }
        ffi::on_command(None);
        loader::remove_commands(&self.core);
        placeholders::unregister();
        self.save_cooldowns();
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent SoulMenus);

/// The file with the running cooldowns.
const COOLDOWNS: &str = "cooldowns.txt";

impl SoulMenus {
    fn load_cooldowns(&self) {
        let Ok(folder) = soulshale_plugin::data_dir() else {
            return;
        };
        match std::fs::read_to_string(folder.join(COOLDOWNS)) {
            Ok(text) => self.core.cooldowns.load(&text, cooldown::now()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => soulshale_plugin::warn!("cannot read {COOLDOWNS}: {e}"),
        }
    }

    fn save_cooldowns(&self) {
        let Ok(folder) = soulshale_plugin::data_dir() else {
            return;
        };
        let (file, new) = (folder.join(COOLDOWNS), folder.join("cooldowns.txt.tmp"));
        // Written next to the old file first: a crash leaves one of both whole.
        let saved = std::fs::write(&new, self.core.cooldowns.save(cooldown::now()))
            .and_then(|()| std::fs::rename(&new, &file));
        if let Err(e) = saved {
            soulshale_plugin::warn!("cannot write {COOLDOWNS}, running cooldowns are lost: {e}");
        }
    }
}

fn events(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    // First of all handlers, so that others see the click is taken.
    load.on::<event::InventoryClick>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            let Some(session) = own_menu(&this.core, e.player(), e.flags(), e.menu_type()) else {
                return Ok(());
            };
            e.cancel();
            let click = match (e.click(), e.button()) {
                (click::PICKUP, 0) => Click::Left,
                (click::PICKUP, _) => Click::Right,
                (click::QUICK_MOVE, 0) => Click::ShiftLeft,
                (click::QUICK_MOVE, _) => Click::ShiftRight,
                (click::CLONE, _) => Click::Middle,
                (click::SWAP | click::THROW, _) => Click::Key,
                _ => return Ok(()),
            };
            let now = cooldown::now();
            if let Some(item) = window::clicked_item(&this.core, &session, e.slot(), click, now) {
                let core = Arc::clone(&this.core);
                // Not in the event: the server is in the middle of the click.
                run_on(Owner::of_entity(e.player()), 0, move |ctx| {
                    window::clicked(&core, ctx, &session, item, click);
                    Ok(())
                })?;
            }
            Ok(())
        })?;
    load.on::<event::InventoryDrag>()
        .priority(Priority::LOWEST)
        .handle(|this, _, e| {
            if own_menu(&this.core, e.player(), e.flags(), e.menu_type()).is_some() {
                e.cancel();
            }
            Ok(())
        })?;
    // Nested: opening a menu closes the one before within the call.
    load.on::<event::InventoryClose>()
        .nested()
        .handle(|this, ctx, e| {
            window::on_close(&this.core, ctx, e.player(), e.container());
            Ok(())
        })?;
    load.on::<event::PlayerCommand>()
        .ignore_cancelled()
        .handle(|this, _, e| {
            if window::typed_command(&this.core, e.player(), e.text())? {
                e.cancel();
            }
            Ok(())
        })?;
    load.on::<event::PlayerJoin>().handle(|this, _, e| {
        let (core, player) = (Arc::clone(&this.core), e.player());
        run_on(Owner::of_entity(player), 1, move |ctx| {
            window::sync_meta(&core, ctx, player);
            // A crash may have saved items of an open menu with the player.
            window::sweep(ctx, player);
            Ok(())
        })
        .map(drop)
    })?;
    load.on::<event::PlayerLeave>().handle(|this, _, e| {
        this.core.forget(e.player());
        Ok(())
    })?;
    Ok(())
}

/// The menu a click belongs to. A player whose window is another one than we think gets rid
/// of the session: it must never block the clicks in other windows.
fn own_menu(core: &Core, player: Uuid, flags: u32, menu_type: &str) -> Option<Arc<Session>> {
    let session = core.session(player)?;
    if flags & menu_flag::PLUGIN != 0 && menu_type == session.menu.kind.id {
        return Some(session);
    }
    core.end(player, |s| s.id == session.id);
    None
}
