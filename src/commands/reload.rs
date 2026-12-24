//! `/soulmenus reload`.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::Invocation;
use soulshale_plugin::prelude::*;

use super::Asker;
use crate::logic::markup::escape;
use crate::menus::load::{self, Report};
use crate::placeholders;
use crate::state::Core;

/// Problems shown to who reloads; the log has all of them.
const SHOWN_PROBLEMS: usize = 8;

/// Reads files, so it runs in the background.
pub(crate) fn reload(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    // Two at once could finish out of order and leave the older files loaded.
    if core.reloading.swap(true, Ordering::SeqCst) {
        asker.tell(core, "reload.running", &[]);
        return Ok(0);
    }
    let name = inv.string("menu").map(str::to_owned);
    let core = Arc::clone(core);
    let flag = Arc::clone(&core);
    let started = soulshale_plugin::scheduler::run_async(move || {
        let report = match &name {
            Some(name) => load::reload_one(&core, name),
            None => {
                let report = load::reload(&core);
                if let Err(e) = placeholders::register(&core) {
                    soulshale_plugin::warn!("cannot register the placeholders: {e}");
                }
                Some(report)
            }
        };
        core.reloading.store(false, Ordering::SeqCst);
        match report {
            Some(report) => reloaded(&core, asker, &report),
            None => {
                let name = name.unwrap_or_default();
                asker.configured(&core, "unknown_menu", &[("menu", &name)]);
            }
        }
    });
    if started.is_err() {
        flag.reloading.store(false, Ordering::SeqCst);
    }
    started?;
    Ok(1)
}

fn reloaded(core: &Core, asker: Asker, report: &Report) {
    let count = report.problems.len();
    let menus = report.menus.to_string();
    let key = match count {
        0 => "reload.done",
        1 => "reload.problem",
        _ => "reload.problems",
    };
    asker.tell(
        core,
        key,
        &[("count", &menus), ("problems", &count.to_string())],
    );
    // The console has them in the log.
    if asker.0.is_none() {
        return;
    }
    for problem in report.problems.iter().take(SHOWN_PROBLEMS) {
        asker.mini(&format!(
            "<dark_gray>-</dark_gray> <red>{}",
            escape(problem)
        ));
    }
    if count > SHOWN_PROBLEMS {
        let more = (count - SHOWN_PROBLEMS).to_string();
        asker.tell(core, "reload.more", &[("count", &more)]);
    }
}
