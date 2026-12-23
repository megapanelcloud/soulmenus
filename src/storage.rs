//! Everything that is read from and written to disk: the menu folder, the running cooldowns
//! and the values kept with a player.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::abi::data_type;
use soulshale_plugin::scheduler::{run_async, run_on};
use soulshale_plugin::{DataHolder, Owner, Result};

use crate::logic::cooldown::{self, Cooldowns};
use crate::logic::meta::{Value, Values};
use crate::state::{Core, lock};

/// The menus a new server starts with.
pub(crate) const EXAMPLES: &[(&str, &str)] = &[
    ("main.yml", include_str!("../menus/main.yml")),
    ("shop.yml", include_str!("../menus/shop.yml")),
    ("profile.yml", include_str!("../menus/profile.yml")),
];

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
pub(crate) fn files(folder: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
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

/// The file with the running cooldowns.
const COOLDOWNS: &str = "cooldowns.txt";

/// Takes over the cooldowns that were running when the plugin stopped.
pub(crate) fn load_cooldowns(cooldowns: &Cooldowns) {
    let Ok(folder) = soulshale_plugin::data_dir() else {
        return;
    };
    match std::fs::read_to_string(folder.join(COOLDOWNS)) {
        Ok(text) => cooldowns.load(&text, cooldown::now()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => soulshale_plugin::warn!("cannot read {COOLDOWNS}: {e}"),
    }
}

/// How long changes of cooldowns are collected before they are written.
const SAVE_AFTER_TICKS: u64 = 20;

/// Writes the cooldowns in a moment, so that a crash loses little.
pub(crate) fn save_cooldowns_soon(core: &Arc<Core>) {
    if core.unsaved.swap(true, Ordering::SeqCst) {
        return;
    }
    let due = Arc::clone(core);
    let scheduled = run_on(Owner::Global, SAVE_AFTER_TICKS, move |_| {
        let core = Arc::clone(&due);
        run_async(move || save_cooldowns(&core))?;
        Ok(())
    });
    if let Err(e) = scheduled {
        core.unsaved.store(false, Ordering::SeqCst);
        soulshale_plugin::warn!("cannot save the cooldowns yet: {e}");
    }
}

/// Writes the running cooldowns.
pub(crate) fn save_cooldowns(core: &Core) {
    let Ok(folder) = soulshale_plugin::data_dir() else {
        return;
    };
    let (file, new) = (folder.join(COOLDOWNS), folder.join("cooldowns.txt.tmp"));
    // Only this module takes the lock, and nothing under it calls the server.
    let _writing = lock(&core.saving);
    // Cleared before reading: what changes from now on is written the next time.
    core.unsaved.store(false, Ordering::SeqCst);
    // Written next to the old file first: a crash leaves one of both whole.
    let saved = std::fs::write(&new, core.cooldowns.save(cooldown::now()))
        .and_then(|()| std::fs::rename(&new, &file));
    if let Err(e) = saved {
        soulshale_plugin::warn!("cannot write {COOLDOWNS}, running cooldowns are lost: {e}");
    }
}

/// Reads the values of a player's persistent data that have one of our types.
pub fn read_all(holder: &impl DataHolder) -> Result<Values> {
    let mut out = Values::new();
    for key in holder.data_keys()? {
        if let Some(value) = read(holder, &key)? {
            out.insert(key, value);
        }
    }
    Ok(out)
}

pub fn read(holder: &impl DataHolder, key: &str) -> Result<Option<Value>> {
    let Some((kind, _)) = holder.data(key)? else {
        return Ok(None);
    };
    Ok(match kind {
        data_type::INT => holder.get_data(key)?.map(Value::Integer),
        data_type::LONG => holder.get_data(key)?.map(Value::Long),
        data_type::DOUBLE => holder.get_data(key)?.map(Value::Double),
        data_type::STRING => holder.get_data(key)?.map(Value::Text),
        data_type::BYTE => holder.get_data(key)?.map(Value::Bool),
        _ => None,
    })
}

pub fn write(holder: &impl DataHolder, key: &str, value: Option<&Value>) -> Result<()> {
    match value {
        None => holder.remove_data(key),
        Some(Value::Integer(n)) => holder.put_data(key, *n),
        Some(Value::Long(n)) => holder.put_data(key, *n),
        Some(Value::Double(n)) => holder.put_data(key, *n),
        Some(Value::Text(t)) => holder.put_data(key, t.clone()),
        Some(Value::Bool(b)) => holder.put_data(key, *b),
    }
}
