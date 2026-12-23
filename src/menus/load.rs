//! Reads the menu folder into the menus the plugin knows.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use soulshale_plugin::raw;

use crate::commands::menu_commands::update_commands;
use crate::config::{DEFAULTS, Settings};
use crate::logic::markup::Mode;
use crate::logic::menu::Menu;
use crate::state::{Core, Menus, lock};
use crate::storage::{files, menu_folder};

/// What a reload found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub menus: usize,
    /// One line per mistake, with the file it is in.
    pub problems: Vec<String>,
}

/// Reads all menus of a folder. A menu is named like its file. `old` keeps the menu of a file
/// that cannot be read, so that a typo does not take a running menu away.
pub fn read_menus(folder: &Path, mode: Mode, old: &Menus) -> (Menus, Report) {
    let mut menus = Menus::new();
    let mut report = Report::default();
    let mut commands: BTreeMap<String, String> = BTreeMap::new();
    for path in files(folder, &mut report.problems) {
        let shown = path
            .strip_prefix(folder)
            .unwrap_or(&path)
            .display()
            .to_string();
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let id = name.to_lowercase();
        if menus.contains_key(&id) {
            report.problems.push(format!(
                "{shown}: skipped, another file already has the menu `{name}`"
            ));
            continue;
        }
        let (menu, problems) = match std::fs::read_to_string(&path) {
            Ok(text) => Menu::read(&name, &text, mode),
            Err(e) => (None, vec![e.to_string()]),
        };
        report
            .problems
            .extend(problems.into_iter().map(|p| format!("{shown}: {p}")));
        let menu = match (menu, old.get(&id)) {
            (Some(menu), _) => Arc::new(menu),
            (None, Some(old)) => {
                report
                    .problems
                    .push(format!("{shown}: the menu stays as it was before"));
                Arc::clone(old)
            }
            (None, None) => continue,
        };
        for command in &menu.commands {
            if let Some(other) = commands.insert(command.clone(), name.clone()) {
                report.problems.push(format!(
                    "{shown}: /{command} opens the menu `{other}` already"
                ));
                commands.insert(command.clone(), other);
            }
        }
        menus.insert(id, menu);
    }
    report.menus = menus.len();
    (menus, report)
}

/// Reads the config and all menus again.
pub fn reload(core: &Core) -> Report {
    let mut problems = Vec::new();
    let settings = match raw::data::config_load(DEFAULTS) {
        Ok(()) => Settings::read(&core.config, &mut problems),
        Err(e) => {
            problems.push(format!("the settings stay as they were: {e}"));
            Settings::clone(&core.settings.get())
        }
    };
    let mode = settings.text;
    core.settings.set(settings);
    lock(&core.warned).clear();
    let (menus, mut report) = match menu_folder() {
        Ok(folder) => read_menus(&folder, mode, &core.menus.get()),
        Err(e) => (
            Menus::clone(&core.menus.get()),
            Report {
                menus: 0,
                problems: vec![format!("there is no folder for menus: {e}")],
            },
        ),
    };
    core.menus.set(menus);
    problems.append(&mut report.problems);
    problems.extend(update_commands(core));
    for problem in &problems {
        soulshale_plugin::warn!("{problem}");
    }
    Report { problems, ..report }
}

/// Reads one menu again. `None` when no file has that name.
pub fn reload_one(core: &Core, name: &str) -> Option<Report> {
    let folder = menu_folder().ok()?;
    let mode = core.settings.get().text;
    let old = core.menus.get();
    let id = name.to_lowercase();
    let (all, report) = read_menus(&folder, mode, &old);
    let mut menus = Menus::clone(&old);
    match all.get(&id) {
        Some(menu) => menus.insert(id.clone(), Arc::clone(menu)),
        None if old.contains_key(&id) => menus.remove(&id),
        None => return None,
    };
    core.menus.set(menus);
    // Of the other files nothing changes, so their problems are no news.
    let mut problems: Vec<String> = report
        .problems
        .into_iter()
        .filter(|p| {
            let file = p.split(": ").next().unwrap_or_default();
            Path::new(file)
                .file_stem()
                .is_some_and(|s| s.to_string_lossy().to_lowercase() == id)
        })
        .collect();
    problems.extend(update_commands(core));
    for problem in &problems {
        soulshale_plugin::warn!("{problem}");
    }
    Some(Report { menus: 1, problems })
}

#[cfg(test)]
mod tests;
