//! `[meta]`: changes a value of a player.

use soulshale_plugin::{Ctx, Uuid};

use crate::logic::meta::{self, Change};
use crate::state::Core;
use crate::storage;

/// Changes a value of a player and gives back the new one.
pub fn change_meta(
    core: &Core,
    ctx: &Ctx<'_>,
    player: Uuid,
    change: &str,
) -> std::result::Result<Option<meta::Value>, String> {
    let (key, change) = Change::parse(change)?;
    let holder = ctx.player(player).entity();
    let now = storage::read(&holder, &key).map_err(|e| e.to_string())?;
    let value = change.apply(now.as_ref())?;
    storage::write(&holder, &key, value.as_ref()).map_err(|e| e.to_string())?;
    core.set_meta(
        player,
        storage::read_all(&holder).map_err(|e| e.to_string())?,
    );
    Ok(value)
}
