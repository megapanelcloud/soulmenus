//! The commands of the menus as commands of the server.

use std::collections::BTreeMap;

use soulshale_plugin::{PermissionDefault, raw};

use crate::ffi;
use crate::state::{Core, lock};

/// Makes the commands of the menus commands of the server, for completion, the console and
/// command blocks, and removes those no menu has any more. What players type is answered by
/// [`crate::window::typed_command`] before the server looks at it.
pub(crate) fn update_commands(core: &Core) -> Vec<String> {
    let mut problems = Vec::new();
    let mut wanted: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let server = ffi::server_commands();
    let mut registered = lock(&core.registered).clone();
    for menu in core.menus.get().values() {
        let permission = menu.permission.clone().unwrap_or_default();
        // A node of somebody else keeps the default its owner gave it.
        if permission.starts_with("soulmenus.menu.")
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
    // Taken first: the lock is not held while the server is called.
    let registered = std::mem::take(&mut *lock(&core.registered));
    for name in registered.keys() {
        let _ = raw::commands::remove(name);
    }
}
