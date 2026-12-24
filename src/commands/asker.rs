//! Who asked, and how they are answered.

use soulshale_plugin::Invocation;
use soulshale_plugin::prelude::*;

use crate::config::message;
use crate::logic::lang;
use crate::logic::markup::words;
use crate::state::Core;

/// Who gets the answer of a command, also when it comes later from another owner.
#[derive(Clone, Copy)]
pub(crate) struct Asker(pub(super) Option<Player>);

impl Asker {
    pub(super) fn of(inv: &Invocation<'_>) -> Asker {
        Asker(inv.player().ok())
    }

    pub(super) fn say(self, text: &Text) {
        match self.0 {
            // They may have left.
            Some(player) => drop(player.send(text.clone())),
            None => soulshale_plugin::info!("{}", words(text)),
        }
    }

    pub(super) fn mini(self, text: &str) {
        self.say(&Text::mini(text));
    }

    /// The language of who asked; English for the console.
    pub(super) fn language(self, core: &Core) -> String {
        self.0.map(|p| core.language(p.uuid())).unwrap_or_default()
    }

    /// A message the config can replace.
    pub(super) fn configured(self, core: &Core, key: &str, values: &[(&str, &str)]) {
        if let Some(text) = message(&core.config, &self.language(core), key, values) {
            self.say(&text);
        }
    }

    /// A message of the plugin behind its prefix.
    pub(super) fn tell(self, core: &Core, key: &str, values: &[(&str, &str)]) {
        self.mini(&lang::message(None, &self.language(core), key, values));
    }

    pub(super) fn may(self, node: &str) -> bool {
        self.0
            .is_none_or(|p| p.has_permission(node).unwrap_or(false))
    }
}
