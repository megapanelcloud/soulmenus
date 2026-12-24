//! Closing, commands, joining and leaving.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, scheduler::run_on};

use crate::SoulMenus;
use crate::menus;

pub(super) fn register(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    // Nested: opening a menu closes the one before within the call.
    load.on::<event::InventoryClose>()
        .nested()
        .handle(|this, ctx, e| {
            menus::on_close(&this.core, ctx, e.player(), e.container());
            Ok(())
        })?;
    // Sent as the player joins and on every change.
    load.on::<event::PlayerClientOptions>()
        .handle(|this, _, e| {
            this.core.set_locale(e.player(), e.locale());
            Ok(())
        })?;
    load.on::<event::PlayerCommand>()
        .ignore_cancelled()
        .handle(|this, _, e| {
            if menus::typed_command(&this.core, e.player(), e.text())? {
                e.cancel();
            }
            Ok(())
        })?;
    load.on::<event::PlayerJoin>().handle(|this, _, e| {
        let (core, player) = (Arc::clone(&this.core), e.player());
        run_on(Owner::of_entity(player), 1, move |ctx| {
            menus::sync_meta(&core, ctx, player);
            // A crash may have saved items of an open menu with the player.
            menus::sweep(ctx, player);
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
