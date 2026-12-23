//! `[openmenu]`.

use std::sync::Arc;

use soulshale_plugin::Result;

use crate::logic::template::Template;
use crate::menus::viewer::Viewer;
use crate::menus::{self, Request};
use crate::state::{Core, Session};

/// `[openmenu] <menu> [arguments]`: the arguments of the current menu are kept, those given
/// replace the ones the new menu has.
pub(crate) fn open(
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
    let request = Request {
        player: session.player,
        subject: session.subject,
        menu,
        args,
        trusted: false,
        depth: depth + 1,
    };
    menus::open_later(core, request)
}
