//! Menus on the screen: opening, refreshing, clicking and closing them.

mod build;
mod click;
mod close;
mod command;
pub(crate) mod load;
mod open;
mod refresh;
mod render;
pub(crate) mod viewer;

pub(crate) use click::{clicked, clicked_item};
pub(crate) use close::{close, on_close, shut, sweep};
pub(crate) use command::{open_by_command, player_command, typed_command};
pub(crate) use open::{Opened, Request, open, open_later, sync_meta};
pub(crate) use refresh::refresh;
pub(crate) use render::MARK;
