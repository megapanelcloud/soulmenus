//! `[givepermission]` and `[takepermission]`.

use soulshale_plugin::{Result, raw, run_console};

use super::Then;
use crate::state::{Core, Session, uuid_text};

/// Permissions belong to the permission plugin, which has commands for them. Without one, the
/// server itself can grant one until the player leaves.
pub(crate) fn permission(core: &Core, session: &Session, give: bool, node: &str) -> Result<Then> {
    let valid = !node.is_empty()
        && node
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-*:".contains(&b));
    if !valid {
        return Err(soulshale_plugin::Error::msg(format!(
            "`{node}` is no permission"
        )));
    }
    let settings = core.settings.get();
    let own = if give {
        &settings.give_command
    } else {
        &settings.take_command
    };
    let has_perms = || {
        soulshale_plugin::plugins()
            .is_ok_and(|list| list.iter().any(|(id, _)| id == "soulshale-perms"))
    };
    let command = if !own.is_empty() {
        own.as_str()
    } else if has_perms() {
        if give {
            "perms user {player} permission set {permission} true"
        } else {
            "perms user {player} permission unset {permission}"
        }
    } else {
        if core.first_time("permissions") {
            soulshale_plugin::warn!(
                "a menu changes permissions, but there is no soulshale-perms and no command in \
                 [permissions] of config.toml: the change lasts until the player leaves"
            );
        }
        raw::commands::grant(session.player, node, give, 0)?;
        return Ok(Then::Continue);
    };
    run_console(
        &command
            .replace("{player}", &session.player_name)
            .replace("{uuid}", &uuid_text(session.player))
            .replace("{permission}", node),
    )?;
    Ok(Then::Console)
}
