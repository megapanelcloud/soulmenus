//! The buttons of a window: enchanting, stonecutter and loom entries. They fire no click
//! event, and the server would enchant with the items of a menu and take levels for it.

use std::sync::Arc;

use soulshale_plugin::abi::network::packet_state;
use soulshale_plugin::{Result, network};

use crate::state::Core;

/// Drops button presses of players who have a menu open.
pub(crate) fn register(core: &Arc<Core>) -> Result<()> {
    let id = network::packet_id(
        packet_state::PLAY,
        false,
        "minecraft:container_button_click",
    )?;
    let core = Arc::clone(core);
    network::listen(false, packet_state::PLAY, id).handle(move |packet| {
        if core.session(packet.player()).is_some() {
            packet.cancel();
        }
        Ok(())
    })?;
    Ok(())
}
