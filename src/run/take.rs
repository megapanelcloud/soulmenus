//! `[takeitem]`: takes items from the player, checked and taken in one go.

use soulshale_plugin::{Ctx, DataHolder, ItemStack, abi, raw};

use super::Then;
use crate::check::{holder_of, inventory};
use crate::logic::items::Material;
use crate::logic::numbers::parse_number;
use crate::logic::take::take_plan;
use crate::menus::MARK;
use crate::state::{Core, Session};

/// The slots of the main inventory, which items are taken from.
const MAIN: usize = 36;

/// Takes the items or nothing; when nothing is taken, the rest of the list does not run.
pub(crate) fn take_item(
    core: &Core,
    ctx: &Ctx<'_>,
    session: &Session,
    material: &str,
    amount: &str,
) -> Then {
    let Material::Item(id) = Material::parse(material) else {
        return refused(session, &format!("`{material}` is no item"));
    };
    let Some(amount) = parse_number(amount).filter(|n| *n >= 1.0) else {
        return refused(session, &format!("`{amount}` is no number of items"));
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let amount = amount.floor() as u64;
    let Some(stacks) = inventory(ctx, session.player) else {
        return refused(session, "the inventory cannot be read");
    };
    let counts: Vec<(u32, u32)> = (0..)
        .zip(stacks.iter().take(MAIN))
        .filter_map(|(slot, stack)| Some((slot, count_of(stack, &id)?)))
        .collect();
    let Some(plan) = take_plan(&counts, amount) else {
        core.debug(|| format!("{} does not have {amount} of {id}", session.player_name));
        return Then::Stop;
    };
    for (slot, left) in plan {
        let stack = usize::try_from(slot).ok().and_then(|at| stacks.get(at));
        let written = stack.map(|stack| {
            let handle = if left == 0 {
                abi::item_stack::EMPTY
            } else {
                stack.set_count(left)?;
                stack.handle()
            };
            raw::inventories::set_slots(ctx, &holder_of(session.player), slot, &[handle])
        });
        if !matches!(written, Some(Ok(_))) {
            return refused(session, "the items cannot be taken");
        }
    }
    Then::Continue
}

/// The count of a stack of the material that is the player's own.
fn count_of(stack: &ItemStack, id: &str) -> Option<u32> {
    let count = stack.count().ok().filter(|n| *n > 0)?;
    let same = stack.kind().and_then(|kind| kind.name()).ok()? == id;
    (same && !stack.has_data(MARK).unwrap_or(true)).then_some(count)
}

fn refused(session: &Session, why: &str) -> Then {
    soulshale_plugin::warn!(
        "menu {}: [takeitem]: {why}; the commands after it do not run",
        session.menu.name
    );
    Then::Stop
}
