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
        asker.mini("<red>A reload is running already.");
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
            Some(report) => reloaded(asker, &report),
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

fn reloaded(asker: Asker, report: &Report) {
    let count = report.problems.len();
    asker.mini(&format!(
        "<gray>Loaded <white>{}</white> menus{}",
        report.menus,
        match count {
            0 => ".".to_owned(),
            1 => ", <red>with 1 problem:".to_owned(),
            n => format!(", <red>with {n} problems:"),
        }
    ));
    // The console has them in the log.
    if asker.0.is_none() {
        return;
    }
    for problem in report.problems.iter().take(SHOWN_PROBLEMS) {
        asker.mini(&format!("<gray>- <red>{}", escape(problem)));
    }
    if count > SHOWN_PROBLEMS {
        asker.mini(&format!(
            "<gray>and {} more in the log",
            count - SHOWN_PROBLEMS
        ));
    }
}
