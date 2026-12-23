//! What the plugin listens to.

mod click;
pub(crate) mod packet;
mod player;

use soulshale_plugin::{Concurrent, prelude::*};

use crate::SoulMenus;

pub(crate) fn register(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    click::register(load)?;
    player::register(load)
}
