//! The values of texts for one viewer, and what the server knows about it.

use std::collections::BTreeMap;

use soulshale_plugin::{Ctx, Player, Profile, Uuid, raw, services};

use crate::ffi;
use crate::logic::items::Wearer;
use crate::logic::template::Values;
use crate::state::{Session, uuid_text};

/// Placeholders are asked for `subject`, arguments come from the menu.
pub struct Viewer<'a> {
    pub subject: Uuid,
    pub subject_name: &'a str,
    pub args: &'a BTreeMap<String, String>,
}

impl<'a> Viewer<'a> {
    pub fn of(session: &'a Session) -> Viewer<'a> {
        Viewer {
            subject: session.subject,
            subject_name: &session.subject_name,
            args: &session.args,
        }
    }
}

impl Values for Viewer<'_> {
    fn placeholder(&self, namespace: &str, params: &str) -> Option<String> {
        match services::placeholder(namespace, params, Some(self.subject)) {
            Ok(Some(value)) => Some(value),
            // Without a placeholder plugin (or when it fails) the few that menus cannot do
            // without still work.
            _ if namespace == "player" => self.own(params),
            _ => None,
        }
    }

    fn arg(&self, name: &str) -> Option<String> {
        self.args.get(name).cloned()
    }
}

impl Viewer<'_> {
    fn own(&self, params: &str) -> Option<String> {
        let player = Player::new(self.subject);
        match params {
            "name" => Some(self.subject_name.to_owned()),
            "uuid" => Some(uuid_text(self.subject)),
            "ping" => player.info().ok().map(|i| i.ping.to_string()),
            "world" => ffi::world_folder(player.info().ok()?.world),
            _ => None,
        }
    }
}

/// The viewer's own equipment.
pub struct Wears<'a> {
    pub ctx: &'a Ctx<'a>,
    pub player: Uuid,
}

impl Wearer for Wears<'_> {
    fn worn(&self, slot: &str) -> Option<String> {
        let stack = self.ctx.player(self.player).slot(slot).ok()?;
        if stack.count().ok()? == 0 {
            return None;
        }
        stack.to_snbt().ok()
    }

    /// The skin of a player who is online is known here; clients look up all others.
    fn profile(&self, name: &str) -> Profile {
        let Ok(player) = Player::find(name) else {
            return Profile::named(name);
        };
        let textures = raw::players::profile_properties(player.uuid())
            .ok()
            .and_then(|json| textures_of(&json));
        match textures {
            Some(value) => Profile::textures(value),
            None => Profile::named(name),
        }
    }
}

/// The value of the `textures` property in a list of profile properties.
fn textures_of(json: &str) -> Option<String> {
    let list = crate::logic::snbt::Snbt::parse(json)?;
    list.list()
        .iter()
        .find(|p| p.get("name").and_then(|n| n.text()) == Some("textures"))?
        .get("value")?
        .text()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_skin_of_a_profile() {
        let json =
            r#"[{"name":"x","value":"1"},{"name":"textures","value":"eyJ0=","signature":"s"}]"#;
        assert_eq!(textures_of(json).as_deref(), Some("eyJ0="));
        assert_eq!(textures_of("[]"), None);
        assert_eq!(textures_of(""), None);
    }
}
