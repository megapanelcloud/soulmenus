//! `/soulmenus list`.

use soulshale_plugin::Invocation;
use soulshale_plugin::prelude::*;

use super::Asker;
use crate::logic::markup::escape;
use crate::state::Core;

pub(crate) fn list(core: &Core, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let menus = core.menus.get();
    let size = core.settings.get().page_size;
    let pages = menus.len().div_ceil(size).max(1);
    let page = match inv.string("page") {
        Some("all") => None,
        Some(text) => match text.parse::<usize>() {
            Ok(page) if (1..=pages).contains(&page) => Some(page),
            _ => {
                asker.mini(&format!(
                    "<red>There are the pages 1 to {pages}, and <white>all</white>."
                ));
                return Ok(0);
            }
        },
        None => Some(1),
    };
    let (skip, take) = page.map_or((0, menus.len()), |p| ((p - 1) * size, size));
    let of = page.map_or_else(String::new, |p| format!(", page {p} of {pages}"));
    asker.mini(&format!("<gold>{} menus</gold><gray>{of}", menus.len()));
    for menu in menus.values().skip(skip).take(take) {
        let commands: Vec<String> = menu.commands.iter().map(|c| format!("/{c}")).collect();
        // The name goes into quotes of a tag; file names may have any character.
        let quoted = escape(&menu.name).replace('\'', "\\'");
        asker.mini(&format!(
            "<gray>- <click:suggest_command:'/soulmenus open {quoted}'><yellow>{}</yellow></click> {}",
            escape(&menu.name),
            escape(&commands.join(" "))
        ));
    }
    Ok(1)
}
