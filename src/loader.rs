//! The menu files, and the commands of the menus.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulshale_plugin::{PermissionDefault, Result, raw};

use crate::ffi;
use crate::markup::Mode;
use crate::menu::Menu;
use crate::settings::{DEFAULTS, Settings};
use crate::state::{Core, Menus, lock};

/// The menus a new server starts with.
const EXAMPLES: &[(&str, &str)] = &[
    ("main.yml", include_str!("../menus/main.yml")),
    ("shop.yml", include_str!("../menus/shop.yml")),
    ("profile.yml", include_str!("../menus/profile.yml")),
];

/// What a reload found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub menus: usize,
    /// One line per mistake, with the file it is in.
    pub problems: Vec<String>,
}

pub fn menu_folder() -> Result<PathBuf> {
    Ok(soulshale_plugin::data_dir()?.join("menus"))
}

/// Writes the example menus when there is no menu folder yet.
pub fn write_examples(folder: &Path) -> std::io::Result<()> {
    if folder.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    for (name, text) in EXAMPLES {
        std::fs::write(folder.join(name), text)?;
    }
    Ok(())
}

/// The `.yml` files of a folder and the folders in it, by their path from it.
fn files(folder: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
    let mut found = Vec::new();
    // Deep enough for any order of files; a link in a circle ends here.
    let mut open = vec![(folder.to_owned(), 0)];
    while let Some((folder, depth)) = open.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) => {
                problems.push(format!("cannot read the folder {}: {e}", folder.display()));
                continue;
            }
        };
        for path in entries.flatten().map(|e| e.path()) {
            let is_menu = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("yml") || e.eq_ignore_ascii_case("yaml"));
            if path.is_dir() {
                if depth < 8 {
                    open.push((path, depth + 1));
                }
            } else if is_menu {
                found.push(path);
            }
        }
    }
    found.sort();
    found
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

/// Makes the commands of the menus commands of the server, for completion, the console and
/// command blocks, and removes those no menu has any more. What players type is answered by
/// [`crate::window::typed_command`] before the server looks at it.
fn update_commands(core: &Core) -> Vec<String> {
    let mut problems = Vec::new();
    let mut wanted: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let server = ffi::server_commands();
    let mut registered = lock(&core.registered).clone();
    for menu in core.menus.get().values() {
        let permission = menu.permission.clone().unwrap_or_default();
        if !permission.is_empty()
            && let Err(e) =
                raw::commands::register_permission(&permission, PermissionDefault::Op as u32)
        {
            problems.push(format!("cannot register the permission {permission}: {e}"));
        }
        for command in &menu.commands {
            if server.contains(command) && !registered.contains_key(command) {
                problems.push(format!(
                    "menu {}: /{command} opens the menu for players, in place of the command that has this name",
                    menu.name
                ));
            } else if menu.register {
                wanted
                    .entry(command.clone())
                    .or_insert_with(|| (permission.clone(), !menu.args.is_empty()));
            }
        }
    }
    registered.retain(|name, how| {
        let stays = wanted.get(name) == Some(how);
        if !stays && let Err(e) = raw::commands::remove(name) {
            problems.push(format!("cannot remove the command /{name}: {e}"));
        }
        stays
    });
    for (name, how) in wanted {
        if registered.contains_key(&name) {
            continue;
        }
        match ffi::add_command(&name, &how.0, how.1) {
            Ok(()) => {
                registered.insert(name, how);
            }
            Err(e) => problems.push(format!("/{name} has no completion: {e}")),
        }
    }
    *lock(&core.registered) = registered;
    problems
}

/// Removes the commands of the menus when the plugin stops.
pub fn remove_commands(core: &Core) {
    for name in std::mem::take(&mut *lock(&core.registered)).keys() {
        let _ = raw::commands::remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is removed at the end of a test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path =
                std::env::temp_dir().join(format!("soulmenus-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Folder(path)
        }
        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const MENU: &str = "open_command: go\nitems:\n  a: {material: STONE, slot: 0}\n";

    #[test]
    fn the_examples_have_no_mistakes() {
        let folder = Folder::new("examples");
        write_examples(&folder.0).unwrap();
        let (menus, report) = read_menus(&folder.0, Mode::Auto, &Menus::new());
        assert_eq!(report.problems, Vec::<String>::new());
        assert_eq!(menus.len(), EXAMPLES.len());
    }

    #[test]
    fn existing_folders_stay_as_they_are() {
        let folder = Folder::new("existing");
        folder.write("own.yml", MENU);
        write_examples(&folder.0).unwrap();
        let (menus, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
        assert_eq!(menus.keys().collect::<Vec<_>>(), ["own"]);
    }

    #[test]
    fn folders_doubles_and_shared_commands() {
        let folder = Folder::new("doubles");
        folder.write("A.yml", MENU);
        folder.write("more/a.yml", MENU);
        folder.write("more/b.YAML", MENU);
        folder.write("readme.txt", "x");
        let (menus, report) = read_menus(&folder.0, Mode::Auto, &Menus::new());
        assert_eq!(menus.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(menus["a"].name, "A");
        assert_eq!(report.problems.len(), 2, "{:?}", report.problems);
    }

    #[test]
    fn a_broken_file_keeps_its_menu() {
        let folder = Folder::new("broken");
        folder.write("a.yml", MENU);
        let (old, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
        folder.write("a.yml", "items: [");
        let (menus, report) = read_menus(&folder.0, Mode::Auto, &old);
        assert!(Arc::ptr_eq(&menus["a"], &old["a"]));
        assert_eq!(report.problems.len(), 2);
        let (menus, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
        assert!(menus.is_empty());
    }
}
