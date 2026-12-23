//! Makes the stack of a rendered item.

use soulshale_plugin::{ItemStack, Key, Result};

use crate::logic::items::{Base, LoreMode, Rendered};

/// The empty stack.
pub fn nothing() -> ItemStack {
    ItemStack::from_handle(soulshale_plugin::abi::item_stack::EMPTY)
}

/// Makes the stack. What the server refuses goes to `report`; the item shows without it.
pub(crate) fn stack_of(look: &Rendered, mut report: impl FnMut(String)) -> Result<ItemStack> {
    let stack = match &look.base {
        Base::Nothing => return Ok(nothing()),
        Base::Item(id) => match ItemStack::of(id, 1) {
            Ok(stack) => stack,
            Err(e) => {
                report(format!("there is no item `{id}`, STONE is shown: {e}"));
                ItemStack::of("minecraft:stone", 1)?
            }
        },
        Base::Copy(snbt) => match ItemStack::from_snbt(snbt) {
            Ok(stack) => stack,
            Err(e) => {
                report(format!("this is no item, STONE is shown: {snbt}: {e}"));
                ItemStack::of("minecraft:stone", 1)?
            }
        },
    };
    let mut set = |name: &str, snbt: &str| {
        if let Err(e) = stack.set_component(name, snbt) {
            report(format!("the server refuses `{name}` = {snbt}: {e}"));
        }
    };
    for (name, snbt) in &look.components {
        set(name, snbt);
    }
    if let Some((mode, lore)) = &look.lore {
        let own = stack
            .component("minecraft:lore")
            .ok()
            .filter(|own| own.trim() != "[]");
        match (mode, own) {
            (LoreMode::Override, _) | (_, None) => set("minecraft:lore", lore),
            (LoreMode::Ignore, Some(_)) => {}
            (LoreMode::Top, Some(own)) => set("minecraft:lore", &join(lore, &own)),
            (LoreMode::Bottom, Some(own)) => set("minecraft:lore", &join(&own, lore)),
        }
    }
    let most = max_stack(stack.kind()?);
    stack.set_count(look.count.min(most))?;
    Ok(stack)
}

fn max_stack(kind: Key) -> u32 {
    soulshale_plugin::item_type(kind).map_or(64, |t| t.max_stack_size.max(1))
}

/// Two SNBT lists as one.
fn join(a: &str, b: &str) -> String {
    let inner = |list: &str| {
        let list = list.trim();
        list.strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
            .unwrap_or(list)
            .trim()
            .to_owned()
    };
    let parts: Vec<String> = [inner(a), inner(b)]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    format!("[{}]", parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_lore() {
        assert_eq!(join("[\"a\"]", "[\"b\",\"c\"]"), "[\"a\",\"b\",\"c\"]");
        assert_eq!(join("[]", "[\"b\"]"), "[\"b\"]");
    }
}
