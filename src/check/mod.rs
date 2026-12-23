//! Answers requirements for a player.

mod has_item;
mod inventory;

use std::sync::Arc;

use soulshale_plugin::services::Economy;
use soulshale_plugin::{Ctx, Player, Uuid, World};

use crate::logic::cooldown;
use crate::logic::meta;
use crate::logic::numbers::{is_uuid, parse_number};
use crate::logic::requirement::{Object, Requirements, Test, compare, found};
use crate::logic::template::Template;
use crate::menus::viewer::Viewer;
use crate::run::run;
use crate::state::{Core, Session, id};
use crate::storage;
use has_item::has_item;
pub(crate) use inventory::{holder_of, inventory};

/// Whether the player meets the requirements. Runs their commands.
pub fn met(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    requirements: &Requirements,
    depth: u8,
) -> bool {
    let viewer = Viewer::of(session);
    let met = requirements.met(
        |test| {
            let answer = answer(core, ctx, session, &viewer, test);
            core.debug(|| format!("{}: {test:?}: {answer:?}", session.player_name));
            answer
        },
        |commands| run(core, ctx, session, commands, depth),
    );
    if !met {
        run(core, ctx, session, &requirements.deny, depth);
    }
    met
}

/// Whether a check is met; `None` when it cannot be answered, which counts as not met.
fn answer(
    core: &Core,
    ctx: &Ctx<'_>,
    session: &Session,
    viewer: &Viewer<'_>,
    test: &Test,
) -> Option<bool> {
    let player = session.player;
    let online = Player::new(player);
    let number = |t: &Template| {
        let text = t.render(viewer);
        let number = parse_number(&text);
        if number.is_none() {
            core.debug(|| format!("`{text}` is no number"));
        }
        number
    };
    let has = |node: &Template| online.has_permission(node.render(viewer).trim()).ok();
    Some(match test {
        Test::Never => return None,
        Test::Permission(node) => has(node)?,
        Test::Permissions { nodes, minimum } => {
            let mut count = 0;
            for node in nodes {
                count += usize::from(has(node)?);
            }
            count >= *minimum
        }
        Test::Money(amount) => has_money(core, player, number(amount)?)?,
        Test::Exp { amount, levels } => has_exp(ctx, player, number(amount)?, *levels)?,
        Test::Item(wanted) => has_item(ctx, player, viewer, wanted)?,
        Test::Meta { key, kind, value } => {
            let key = meta::key(&key.render(viewer))?;
            let have = storage::read(&ctx.player(player).entity(), &key).ok()?;
            have.is_some_and(|v| v.kind() == *kind && v.meets(&value.render(viewer)))
        }
        Test::Near {
            world,
            at: [x, y, z],
            distance,
        } => {
            let at = online.position().ok()?;
            let world = World::find(world.render(viewer).trim()).ok()?;
            let (dx, dy, dz) = (
                at.pos.x - number(x)?,
                at.pos.y - number(y)?,
                at.pos.z - number(z)?,
            );
            let distance = number(distance)?;
            world == World(at.world) && dx * dx + dy * dy + dz * dz <= distance * distance
        }
        Test::Cooldown(name) => {
            let left =
                core.cooldowns
                    .remaining(id(player), name.render(viewer).trim(), cooldown::now());
            left > 0
        }
        Test::Expression(expression) => expression.eval(viewer)?.truthy(),
        Test::Text {
            input,
            output,
            how,
            ignore_case,
        } => compare(
            *how,
            *ignore_case,
            &input.render(viewer),
            &output.render(viewer),
        ),
        Test::Number { input, output, how } => how.holds(number(input)?, number(output)?),
        // A regex that takes too long is given up and not met.
        Test::Matches { input, regex } => found(regex, &input.render(viewer))?,
        Test::Length { input, min, max } => {
            let length = input.render(viewer).chars().count();
            length >= *min && max.is_none_or(|max| length <= max)
        }
        Test::Object { input, object } => is_object(&input.render(viewer), *object),
    })
}

fn has_money(core: &Core, player: Uuid, amount: f64) -> Option<bool> {
    match Economy::balance(player, "") {
        Ok(balance) => Some(balance >= amount),
        Err(e) => {
            if core.first_time("money") {
                soulshale_plugin::warn!(
                    "a menu asks for money, but there is no economy plugin that answers: {e}"
                );
            }
            None
        }
    }
}

fn has_exp(ctx: &Ctx<'_>, player: Uuid, amount: f64, levels: bool) -> Option<bool> {
    let me = ctx.player(player);
    let level = me.xp_level().ok()?;
    let have = if levels {
        level
    } else {
        crate::logic::exp::total(level, me.xp_progress().ok()?)
    };
    #[allow(clippy::cast_precision_loss)]
    let have = have as f64;
    Some(have >= amount)
}

fn is_object(text: &str, object: Object) -> bool {
    let text = text.trim();
    match object {
        Object::Int => text.parse::<i32>().is_ok(),
        Object::Double => text.parse::<f64>().is_ok_and(f64::is_finite),
        Object::Player => Player::find(text).is_ok(),
        Object::Uuid => is_uuid(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects() {
        assert!(is_object("5", Object::Int) && !is_object("5.5", Object::Int));
        assert!(is_object("5.5", Object::Double) && !is_object("x", Object::Double));
    }
}
