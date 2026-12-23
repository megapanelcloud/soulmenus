//! SoulMenus: GUI menus from YAML files, a native Soulshale plugin that reads the menu files
//! of DeluxeMenus.
//!
//! How it fits together:
//!
//! * [`logic`] reads menu files into plain data and holds the rules; it never calls the server;
//! * [`menus`] opens, refreshes and closes menus, [`check`] answers requirements, [`run`]
//!   carries out actions: these talk to the server;
//! * [`commands`] is `/soulmenus`, [`events`] what the plugin listens to, [`placeholders`]
//!   answers `%soulmenus_…%`;
//! * [`config`], [`storage`] (files and player data) and [`state`], which all of them share.
//!
//! Handlers run on the owner of their subject and on many threads at once. No lock is held
//! during a call to the server, and what changes a player runs as a task on the player's owner.

mod check;
mod commands;
mod config;
#[cfg(test)]
mod docs;
mod events;
mod ffi;
mod logic;
mod menus;
mod placeholders;
mod run;
mod state;
mod storage;

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, ConcurrentPlugin};

use crate::config::Settings;
use crate::state::Core;

pub struct SoulMenus {
    core: Arc<Core>,
}

impl ConcurrentPlugin for SoulMenus {
    /// Open menus must close before the plugin stops: without it nobody would keep players
    /// from taking the items. That needs the worlds of all players.
    const EXCLUSIVE_LIFECYCLE: bool = true;

    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(config::DEFAULTS)?;
        let mut problems = Vec::new();
        let settings = Settings::read(&config, &mut problems);
        for problem in problems {
            soulshale_plugin::warn!("config.toml: {problem}");
        }
        let core = Arc::new(Core::new(config, settings));
        load.channel("bungeecord:main")?;
        events::register(load)?;
        events::packet::register(&core)?;
        commands::permissions(load)?;
        commands::register(load, &core)?;
        Ok(SoulMenus { core })
    }

    fn enable(&self, ctx: &Ctx<'_>) -> Result<()> {
        let core = Arc::clone(&self.core);
        ffi::on_command(Some(Box::new(move |player, name, typed| match player {
            Some(player) => {
                if let Err(e) = menus::open_by_command(&core, player, name, typed, 0) {
                    soulshale_plugin::warn!("/{name}: {e}");
                }
            }
            None => soulshale_plugin::info!(
                "only players can open menus; use /soulmenus open <menu> <player>"
            ),
        })));
        match storage::menu_folder().map(|folder| storage::write_examples(&folder)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => soulshale_plugin::warn!("cannot write the example menus: {e}"),
            Err(e) => soulshale_plugin::warn!("there is no folder for menus: {e}"),
        }
        let report = menus::load::reload(&self.core);
        placeholders::register(&self.core)?;
        storage::load_cooldowns(&self.core.cooldowns);
        for player in Player::online()? {
            menus::sync_meta(&self.core, ctx, player.uuid());
        }
        soulshale_plugin::info!("{} menus loaded", report.menus);
        Ok(())
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        for session in self.core.sessions() {
            if let Err(e) = menus::shut(&self.core, ctx, &session) {
                soulshale_plugin::warn!("cannot close the menu of {}: {e}", session.player_name);
            }
        }
        ffi::on_command(None);
        commands::menu_commands::remove_commands(&self.core);
        placeholders::unregister();
        storage::save_cooldowns(&self.core);
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent SoulMenus);
