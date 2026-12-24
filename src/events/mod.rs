//! What the plugin listens to.

mod click;
mod player;
mod windows;

use soulshale_plugin::{Concurrent, prelude::*};

use crate::SoulMenus;

pub(crate) fn register(load: &mut Load<SoulMenus, Concurrent>) -> Result<()> {
    click::register(load)?;
    windows::register(load)?;
    player::register(load)
}
