//! `/soulmenus list`.

use soulshale_plugin::Invocation;
use soulshale_plugin::prelude::*;

use super::Asker;
use crate::logic::lang;
use crate::logic::markup::{escape, quote};
use crate::state::Core;

/// How many pages a list of `count` menus has.
pub(crate) fn pages(count: usize, size: usize) -> usize {
    count.div_ceil(size.max(1)).max(1)
}

pub(crate) fn list(core: &Core, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let menus = core.menus.get();
    let size = core.settings.get().page_size;
    let pages = pages(menus.len(), size);
    let page = match inv.string("page") {
        Some("all") => None,
        Some(text) => match text.parse::<usize>() {
            Ok(page) if (1..=pages).contains(&page) => Some(page),
            _ => {
                asker.tell(core, "list.page", &[("pages", &pages.to_string())]);
                return Ok(0);
            }
        },
        None => Some(1),
    };
    if menus.is_empty() {
        asker.tell(core, "list.empty", &[]);
        return Ok(1);
    }
    let language = asker.language(core);
    let text = |key| lang::text(&language, key);
    let count = menus.len().to_string();
    let (skip, take) = page.map_or((0, menus.len()), |p| ((p - 1) * size, size));
    let title = match page {
        Some(p) => lang::fill(
            text("list.title"),
            &[
                ("count", &count),
                ("page", &p.to_string()),
                ("pages", &pages.to_string()),
            ],
        ),
        None => lang::fill(text("list.title.all"), &[("count", &count)]),
    };
    asker.mini(&title);
    for menu in menus.values().skip(skip).take(take) {
        let commands: Vec<String> = menu.commands.iter().map(|c| format!("/{c}")).collect();
        let open = quote(&format!("/soulmenus open {}", menu.name));
        asker.mini(&format!(
            "<dark_gray>-</dark_gray> <click:suggest_command:'{open}'><hover:show_text:'{}'><white>{}</white></hover></click> <gray>{}",
            quote(text("list.click")),
            escape(&menu.name),
            escape(&commands.join(" "))
        ));
    }
    if let Some(page) = page.filter(|_| pages > 1) {
        let link = |to: usize, key| {
            format!(
                "<click:run_command:'/soulmenus list {to}'><gold>{}</gold></click>",
                text(key)
            )
        };
        let mut links = Vec::new();
        if page > 1 {
            links.push(link(page - 1, "list.previous"));
        }
        if page < pages {
            links.push(link(page + 1, "list.next"));
        }
        asker.mini(&links.join("  "));
    }
    Ok(1)
}
