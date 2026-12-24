//! `/soulmenus meta`.

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Invocation, scheduler::run_on};

use super::{Asker, Tree};
use crate::SoulMenus;
use crate::logic::markup::escape;
use crate::logic::meta;
use crate::run::change_meta;
use crate::state::Core;
use crate::storage;

pub(crate) fn meta_tree() -> Tree {
    let run = |this: &SoulMenus, _: &Ctx<'_>, inv: &Invocation<'_>| change(&this.core, inv);
    Command::argument("player", ArgType::Player)
        .then(Command::literal("list").executes(run))
        .then(
            Command::literal("show")
                .then(Command::argument("key", ArgType::GreedyString).executes(run)),
        )
        .then(
            Command::argument("change", ArgType::GreedyString)
                .suggests(|_, _, request| Ok(meta_suggestions(request.remaining())))
                .executes(run),
        )
}

/// Completes `<action> <key> <type> <value>`; the server replaces the whole text.
fn meta_suggestions(typed: &str) -> Vec<String> {
    let (before, word) = typed.rsplit_once(' ').map_or(("", typed), |(b, w)| (b, w));
    let words: Vec<&str> = before.split_whitespace().collect();
    let choices: &[&str] = match words.as_slice() {
        [] => &["set", "remove", "add", "subtract", "switch"],
        ["set", _] => &meta::Kind::NAMES,
        ["add" | "subtract", _] => &["INTEGER", "LONG", "DOUBLE"],
        ["set", _, kind] if kind.eq_ignore_ascii_case("boolean") => &["true", "false"],
        _ => &[],
    };
    choices
        .iter()
        .filter(|c| c.to_lowercase().starts_with(&word.to_lowercase()))
        .map(|c| {
            if before.is_empty() {
                (*c).to_owned()
            } else {
                format!("{before} {c}")
            }
        })
        .collect()
}

pub(crate) fn change(core: &Arc<Core>, inv: &Invocation<'_>) -> Result<i32> {
    let asker = Asker::of(inv);
    let Some(player) = inv.players("player").first().copied() else {
        return Ok(0);
    };
    let show = inv.string("key").map(str::to_owned);
    let change = inv.string("change").map(str::to_owned);
    let core = Arc::clone(core);
    run_on(Owner::of_entity(player), 0, move |ctx| {
        let name = Player::new(player).name()?;
        let player_value = [("player", name.as_str())];
        if let Some(change) = change {
            match change_meta(&core, ctx, player, &change) {
                Ok(Some(value)) => asker.tell(
                    &core,
                    "meta.set",
                    &[("player", &name), ("value", &value.to_string())],
                ),
                Ok(None) => asker.tell(&core, "meta.removed", &player_value),
                Err(why) => asker.tell(&core, "error", &[("reason", &why)]),
            }
            return Ok(());
        }
        let wanted = show.as_deref().map(meta::key);
        let values = storage::read_all(&ctx.player(player).entity())?;
        let mut found = false;
        for (key, value) in values {
            if wanted.as_ref().is_none_or(|w| w.as_ref() == Some(&key)) {
                found = true;
                asker.mini(&format!(
                    "<dark_gray>-</dark_gray> <white>{}</white> <gray>{}</gray> <gold>{}",
                    escape(&key),
                    value.kind().name(),
                    escape(&value.to_string())
                ));
            }
        }
        if !found {
            asker.tell(&core, "meta.none", &player_value);
        }
        Ok(())
    })?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_changes_of_values() {
        assert_eq!(meta_suggestions("s"), ["set", "subtract", "switch"]);
        assert_eq!(
            meta_suggestions("add coins "),
            ["add coins INTEGER", "add coins LONG", "add coins DOUBLE"]
        );
        assert_eq!(meta_suggestions("set a b"), ["set a BOOLEAN"]);
        assert_eq!(meta_suggestions("set a boolean t"), ["set a boolean true"]);
        assert!(meta_suggestions("switch a ").is_empty());
    }
}
