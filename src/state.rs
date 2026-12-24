//! What the plugin knows while it runs: settings, menus, and what each player has open.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use soulshale_plugin::scheduler::TaskId;
use soulshale_plugin::{Config, Uuid};

use crate::config::Settings;
use crate::logic::cooldown::Cooldowns;
use crate::logic::items::Rendered;
use crate::logic::lang;
use crate::logic::menu::Menu;
use crate::logic::meta::Values;

/// Locks; a panic elsewhere while it was held does not matter, no value is left half changed.
/// Never held during a call to the server.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A value that is replaced as a whole.
#[derive(Debug)]
pub struct Shared<T>(RwLock<Arc<T>>);

impl<T> Shared<T> {
    pub fn new(value: T) -> Shared<T> {
        Shared(RwLock::new(Arc::new(value)))
    }
    pub fn get(&self) -> Arc<T> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
    pub fn set(&self, value: T) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(value);
    }
}

/// The loaded menus by their name in lower case.
pub type Menus = BTreeMap<String, Arc<Menu>>;

/// A player as the number of its UUID.
pub fn id(player: Uuid) -> u128 {
    u128::from(player.hi) << 64 | u128::from(player.lo)
}

/// The usual text form of a UUID.
pub fn uuid_text(player: Uuid) -> String {
    let hex = format!("{:032x}", id(player));
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default().to_owned();
    [
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32),
    ]
    .join("-")
}

/// A menu one player has open.
#[derive(Debug)]
pub struct Session {
    pub id: u64,
    pub player: Uuid,
    pub player_name: String,
    /// The player whose placeholders it shows, mostly the same.
    pub subject: Uuid,
    pub subject_name: String,
    pub menu: Arc<Menu>,
    pub args: BTreeMap<String, String>,
    /// The number of the window.
    pub container: AtomicU32,
    pub view: Mutex<View>,
    pub tasks: Mutex<Vec<TaskId>>,
}

/// What a session shows.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// The item in each slot, by its place in the menu.
    pub items: Vec<Option<usize>>,
    pub looks: Vec<Arc<Rendered>>,
    pub title: String,
}

impl Session {
    /// Ends its timers.
    pub fn stop(&self) {
        let tasks = std::mem::take(&mut *lock(&self.tasks));
        for task in tasks {
            // One that ended by itself is no problem.
            let _ = task.cancel();
        }
    }
}

/// What is known about an online player.
#[derive(Debug, Default)]
struct Online {
    session: Option<Arc<Session>>,
    last_menu: Option<String>,
    /// The language of the client, such as `de`.
    language: String,
    /// The values of `[meta]`, copied for placeholders, which are asked for on any thread.
    meta: Values,
    /// Clicks before this time are ignored.
    next_click: u64,
}

pub struct Core {
    pub config: Config,
    pub settings: Shared<Settings>,
    pub menus: Shared<Menus>,
    pub cooldowns: Cooldowns,
    /// Whether a save of the cooldowns is due.
    pub unsaved: AtomicBool,
    /// Held while the cooldown file is written.
    pub saving: Mutex<()>,
    /// Whether `/soulmenus reload` runs.
    pub reloading: AtomicBool,
    /// The menu commands that are commands of the server, with their permission and whether
    /// they take arguments.
    pub registered: Mutex<BTreeMap<String, (String, bool)>>,
    /// Problems with items that were logged already.
    pub warned: Mutex<std::collections::HashSet<String>>,
    players: Mutex<HashMap<u128, Online>>,
    sessions: AtomicU64,
}

impl Core {
    pub fn new(config: Config, settings: Settings) -> Core {
        Core {
            config,
            settings: Shared::new(settings),
            menus: Shared::new(Menus::new()),
            cooldowns: Cooldowns::default(),
            unsaved: AtomicBool::new(false),
            saving: Mutex::default(),
            reloading: AtomicBool::new(false),
            registered: Mutex::default(),
            warned: Mutex::default(),
            players: Mutex::default(),
            sessions: AtomicU64::new(1),
        }
    }

    pub fn menu(&self, name: &str) -> Option<Arc<Menu>> {
        self.menus.get().get(&name.to_lowercase()).cloned()
    }

    /// A number no session had before.
    pub fn next_session(&self) -> u64 {
        self.sessions.fetch_add(1, Ordering::Relaxed)
    }

    fn with<R>(&self, player: Uuid, f: impl FnOnce(&mut Online) -> R) -> R {
        f(lock(&self.players).entry(id(player)).or_default())
    }

    /// Reads without adding a player who left.
    fn look<R>(&self, player: Uuid, f: impl FnOnce(&Online) -> R) -> Option<R> {
        lock(&self.players).get(&id(player)).map(f)
    }

    /// The language of the player's game; empty until the client has told it.
    pub fn language(&self, player: Uuid) -> String {
        self.look(player, |p| p.language.clone())
            .unwrap_or_default()
    }

    pub fn set_locale(&self, player: Uuid, locale: &str) {
        // A client names it; more than a language tag is none.
        if locale.len() <= 16 {
            self.with(player, |p| p.language = lang::language(locale));
        }
    }

    pub fn session(&self, player: Uuid) -> Option<Arc<Session>> {
        self.look(player, |p| p.session.clone()).flatten()
    }

    /// The menu a player has open, or had open last.
    pub fn last_menu(&self, player: Uuid) -> Option<String> {
        self.look(player, |p| p.last_menu.clone()).flatten()
    }

    /// Makes a session the player's; the one before it ends.
    pub fn begin(&self, session: &Arc<Session>) {
        let before = self.with(session.player, |p| p.session.replace(Arc::clone(session)));
        if let Some(before) = before {
            self.ended(&before);
        }
    }

    /// Ends the player's session if `which` accepts it, and gives it back.
    pub fn end(&self, player: Uuid, which: impl FnOnce(&Session) -> bool) -> Option<Arc<Session>> {
        let ended = {
            let mut players = lock(&self.players);
            let online = players.get_mut(&id(player))?;
            if online.session.as_deref().is_some_and(which) {
                online.session.take()
            } else {
                None
            }
        }?;
        self.ended(&ended);
        Some(ended)
    }

    fn ended(&self, session: &Session) {
        session.stop();
        if let Some(p) = lock(&self.players).get_mut(&id(session.player)) {
            p.last_menu = Some(session.menu.name.clone());
        }
    }

    pub fn sessions(&self) -> Vec<Arc<Session>> {
        lock(&self.players)
            .values()
            .filter_map(|p| p.session.clone())
            .collect()
    }

    /// Whether a click counts, and from when the next one does.
    pub fn may_click(&self, player: Uuid, now: u64, wait: u64) -> bool {
        self.with(player, |p| {
            // A clock that was set back must not block clicks for long.
            let blocked = now < p.next_click && p.next_click - now <= 60_000;
            if !blocked {
                p.next_click = now.saturating_add(wait);
            }
            !blocked
        })
    }

    pub fn set_meta(&self, player: Uuid, values: Values) {
        self.with(player, |p| p.meta = values);
    }

    pub fn meta(&self, player: Uuid, key: &str) -> Option<crate::logic::meta::Value> {
        self.look(player, |p| p.meta.get(key).cloned()).flatten()
    }

    /// Forgets a player who left.
    pub fn forget(&self, player: Uuid) {
        let online = lock(&self.players).remove(&id(player));
        if let Some(session) = online.and_then(|p| p.session) {
            session.stop();
        }
    }

    /// Whether this is the first time the problem comes up. Menus fill in values, so the
    /// number of different problems is limited.
    pub fn first_time(&self, problem: &str) -> bool {
        let mut warned = lock(&self.warned);
        warned.len() < 1000 && warned.insert(problem.to_owned())
    }

    pub fn debug(&self, text: impl FnOnce() -> String) {
        if self.settings.get().debug {
            soulshale_plugin::info!("[debug] {}", text());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_show_as_usual() {
        let uuid = Uuid::from_u128(0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5);
        assert_eq!(uuid_text(uuid), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        assert_eq!(id(uuid), 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5);
    }
}
