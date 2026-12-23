//! Which item each slot shows and how it looks.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulshale_plugin::{Ctx, DataHolder, ItemStack, Result};

use super::build::stack_of;
use super::viewer::{Viewer, Wears};
use crate::check;
use crate::logic::items::{Base, Rendered};
use crate::state::{Core, Session};

/// The mark on every item of a menu. One that got out of its menu is found by it.
pub(crate) const MARK: &str = "menu_item";

/// The item each slot shows: the first whose view requirement is met.
pub(crate) fn choose(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    depth: u8,
) -> Vec<Option<usize>> {
    let menu = &session.menu;
    let mut met: Vec<Option<bool>> = vec![None; menu.items.len()];
    let mut shown = |item: usize| {
        if let Some(Some(known)) = met.get(item) {
            return *known;
        }
        let answer = menu.items.get(item).is_some_and(|i| {
            i.view
                .as_ref()
                .is_none_or(|view| check::met(core, ctx, session, view, depth))
        });
        if let Some(slot) = met.get_mut(item) {
            *slot = Some(answer);
        }
        answer
    };
    menu.slots
        .iter()
        .map(|items| items.iter().copied().find(|item| shown(*item)))
        .collect()
}

/// The look of each slot. With `before`, only items with `update` are filled in again.
pub(crate) fn render(
    core: &Core,
    ctx: &Ctx<'_>,
    session: &Session,
    items: &[Option<usize>],
    before: Option<&[Arc<Rendered>]>,
) -> Vec<Arc<Rendered>> {
    let viewer = Viewer::of(session);
    let wears = Wears {
        ctx,
        player: session.player,
    };
    let upright = core.settings.get().upright;
    let empty = Arc::new(Rendered::default());
    let mut done: BTreeMap<usize, Arc<Rendered>> = BTreeMap::new();
    let mut looks = Vec::with_capacity(items.len());
    for (slot, item) in items.iter().enumerate() {
        let look = item.and_then(|at| {
            let item = session.menu.items.get(at)?;
            if let Some(old) = before.and_then(|b| b.get(slot))
                && !item.update
            {
                return Some(Arc::clone(old));
            }
            let look = done
                .entry(at)
                .or_insert_with(|| Arc::new(item.look.render(&viewer, &wears, upright)));
            Some(Arc::clone(look))
        });
        looks.push(look.unwrap_or_else(|| Arc::clone(&empty)));
    }
    looks
}

/// The stacks of the slots, `None` for empty ones.
pub(crate) fn stacks(
    core: &Core,
    session: &Session,
    items: &[Option<usize>],
    looks: &[Arc<Rendered>],
) -> Result<Vec<Option<ItemStack>>> {
    let mut built: BTreeMap<usize, ItemStack> = BTreeMap::new();
    let mut out = Vec::with_capacity(looks.len());
    for (item, look) in items.iter().zip(looks) {
        out.push(match item {
            Some(at) if look.base != Base::Nothing => {
                if !built.contains_key(at) {
                    built.insert(*at, build(core, session, *at, look)?);
                }
                built.get(at).map(ItemStack::try_clone).transpose()?
            }
            _ => None,
        });
    }
    Ok(out)
}

pub(crate) fn build(
    core: &Core,
    session: &Session,
    item: usize,
    look: &Rendered,
) -> Result<ItemStack> {
    let stack = stack_of(look, |problem| {
        let key = session.menu.items.get(item).map_or("", |i| i.key.as_str());
        let problem = format!("menu {}: items.{key}: {problem}", session.menu.name);
        if core.first_time(&problem) {
            soulshale_plugin::warn!("{problem}");
        }
    })?;
    if stack.count()? > 0 {
        stack.put_data(MARK, true)?;
    }
    Ok(stack)
}
