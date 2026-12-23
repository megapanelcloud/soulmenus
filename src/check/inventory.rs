//! The slots of a player's inventory.

use soulshale_plugin::abi::inventories::{Holder, holder};
use soulshale_plugin::{Ctx, ItemStack, Uuid, abi, raw};

/// The main inventory; armour and the off hand follow.
pub(crate) const MAIN: usize = 36;

pub(crate) const OFF_HAND: usize = 40;

const SLOTS: usize = 41;

/// The slots of a player's inventory.
pub fn inventory(ctx: &Ctx<'_>, player: Uuid) -> Option<Vec<ItemStack>> {
    let mut slots = [abi::item_stack::EMPTY; SLOTS];
    raw::inventories::slots(ctx, &holder_of(player), 0, &mut slots).ok()?;
    Some(slots.into_iter().map(ItemStack::from_handle).collect())
}

/// A player's inventory for calls on slots.
pub fn holder_of(player: Uuid) -> Holder {
    Holder {
        size: abi::size_of::<Holder>(),
        kind: holder::ENTITY,
        entity: player,
        pos: abi::BlockPos { x: 0, y: 0, z: 0 },
        world: abi::WorldHandle::NONE,
        container: 0,
    }
}
