//! The placeholders of the plugin, `%soulmenus_…%`. The server asks for them on any thread,
//! so they answer from what the plugin already knows.

use std::sync::Arc;

use soulshale_plugin::services::{self, ServicePriority};
use soulshale_plugin::{Player, Result, Uuid};

use crate::logic::cooldown;
use crate::logic::meta::{self, Kind};
use crate::state::{Core, id};

pub const NAMESPACE: &str = "soulmenus";
/// The namespace of the same placeholders in DeluxeMenus.
pub const OLD_NAMESPACE: &str = "deluxemenus";

/// Registers or removes the namespaces as the settings say.
pub fn register(core: &Arc<Core>) -> Result<()> {
    let old = core.settings.get().old_placeholders;
    let provide = |namespace, priority| {
        let core = Arc::clone(core);
        services::register_placeholders(namespace, priority, move |player, params| {
            answer(&core, player?, params)
        })
    };
    provide(NAMESPACE, ServicePriority::Normal)?;
    if old {
        // Whoever else provides it knows better.
        provide(OLD_NAMESPACE, ServicePriority::Lowest)?;
    } else {
        // An error only says that it was not registered.
        let _ = services::unregister_placeholders(OLD_NAMESPACE);
    }
    Ok(())
}

pub fn unregister() {
    for namespace in [NAMESPACE, OLD_NAMESPACE] {
        let _ = services::unregister_placeholders(namespace);
    }
}

fn answer(core: &Core, player: Uuid, params: &str) -> Option<String> {
    let yes = |b: bool| if b { "yes" } else { "no" }.to_owned();
    // Placeholders of players who are not here have no value.
    Player::new(player).info().ok()?;
    let now = cooldown::now();
    let left = |name: &str| core.cooldowns.remaining(id(player), name, now);
    let session = || core.session(player);
    match params {
        "is_in_menu" => return Some(yes(session().is_some())),
        "opened_menu" => return Some(session().map_or_else(String::new, |s| s.menu.name.clone())),
        "last_menu" => return Some(core.last_menu(player).unwrap_or_default()),
        _ => {}
    }
    if let Some(name) = params.strip_prefix("has_ephemeral_cooldown_") {
        return Some(yes(left(name) > 0));
    }
    if let Some(rest) = params.strip_prefix("ephemeral_cooldown_") {
        return Some(if let Some(name) = rest.strip_prefix("millis_") {
            left(name).to_string()
        } else if let Some(name) = rest.strip_prefix("formatted_") {
            cooldown::format(left(name))
        } else {
            cooldown::seconds(left(rest)).to_string()
        });
    }
    let has = params.strip_prefix("meta_has_value_");
    let question =
        MetaQuestion::parse(has.or_else(|| params.strip_prefix("meta_"))?, has.is_some())?;
    let value = core
        .meta(player, &question.key)
        .filter(|v| question.kind.is_none_or(|kind| v.kind() == kind));
    Some(if has.is_some() {
        yes(value.is_some())
    } else {
        value.map_or(question.default, |v| v.to_string())
    })
}

/// `<key>_<TYPE>_<default>`; keys may have underscores themselves.
#[derive(Debug, PartialEq, Eq)]
struct MetaQuestion {
    key: String,
    kind: Option<Kind>,
    default: String,
}

impl MetaQuestion {
    fn parse(text: &str, type_optional: bool) -> Option<MetaQuestion> {
        // The first word that is a type ends the key.
        let mut start = 0;
        for (at, _) in text.match_indices('_').chain([(text.len(), "")]) {
            let word = text.get(start..at)?;
            if start > 0
                && let Some(kind) = Kind::parse(word)
            {
                return Some(MetaQuestion {
                    key: meta::key(text.get(..start - 1)?)?,
                    kind: Some(kind),
                    default: text.get(at + 1..).unwrap_or_default().to_owned(),
                });
            }
            start = at + 1;
        }
        type_optional
            .then(|| {
                Some(MetaQuestion {
                    key: meta::key(text)?,
                    kind: None,
                    default: String::new(),
                })
            })
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(text: &str, type_optional: bool) -> Option<(String, Option<Kind>, String)> {
        MetaQuestion::parse(text, type_optional).map(|q| (q.key, q.kind, q.default))
    }

    #[test]
    fn meta_placeholders_name_key_type_and_default() {
        let key = |s: &str| format!("soulmenus:{s}");
        assert_eq!(
            question("coins_INTEGER_0", false),
            Some((key("coins"), Some(Kind::Integer), "0".into()))
        );
        assert_eq!(
            question("my_coins_string_no_value", false),
            Some((key("my_coins"), Some(Kind::Text), "no_value".into()))
        );
        assert_eq!(
            question("coins_LONG", false),
            Some((key("coins"), Some(Kind::Long), String::new()))
        );
        assert_eq!(question("coins", false), None);
        assert_eq!(
            question("my_coins", true),
            Some((key("my_coins"), None, String::new()))
        );
        assert_eq!(question("INTEGER", false), None);
    }
}
