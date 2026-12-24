//! Menus as their files describe them.

mod items;
mod kind;
mod localize;
mod read;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::logic::actions::Actions;
use crate::logic::items::Look;
use crate::logic::markup::Markup;
use crate::logic::requirement::Requirements;

/// The slots of the biggest chest menu.
pub(crate) const MAX_SIZE: usize = 54;

#[derive(Clone, Debug)]
pub struct Menu {
    pub name: String,
    pub title: Markup,
    pub kind: Kind,
    /// The commands that open it.
    pub commands: Vec<String>,
    /// Whether the commands become commands of the server. Else the plugin only listens for
    /// them.
    pub register: bool,
    pub args: Vec<Arg>,
    pub usage: Option<Markup>,
    /// The permission a player needs to open it.
    pub permission: Option<String>,
    pub requirement: Option<Requirements>,
    /// Whether a permission lets players skip the requirement.
    pub bypass: bool,
    pub open: Actions,
    pub close: Actions,
    /// Ticks between two refreshes of the whole menu.
    pub refresh: Option<u64>,
    /// Ticks between two updates of the items with `update`.
    pub update: Option<u64>,
    pub items: Vec<Item>,
    /// For each slot the items that may stand there, the first choice first.
    pub slots: Vec<Vec<usize>>,
    /// The menu for readers of other languages, by language code.
    pub variants: BTreeMap<String, Arc<Menu>>,
}

impl Menu {
    /// The menu as a reader of a language sees it.
    pub fn in_language(self: &Arc<Self>, language: &str) -> Arc<Menu> {
        Arc::clone(self.variants.get(language).unwrap_or(self))
    }

    /// Whether this is `menu` or one of its variants.
    pub fn is_of(self: &Arc<Self>, menu: &Arc<Menu>) -> bool {
        Arc::ptr_eq(self, menu) || menu.variants.values().any(|v| Arc::ptr_eq(self, v))
    }
}

/// The kind of window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// The game's menu type.
    pub id: &'static str,
    pub size: usize,
    /// Whether the server hands the items in it to the player when it closes, as it does with
    /// a crafting table.
    pub gives_back: bool,
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: String,
    pub requirement: Option<Requirements>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub update: bool,
    pub view: Option<Requirements>,
    pub look: Look,
    pub clicks: Clicks,
}

/// What clicks on an item do.
#[derive(Clone, Debug, Default)]
pub struct Clicks {
    pub any: Option<OnClick>,
    pub left: Option<OnClick>,
    pub right: Option<OnClick>,
    pub shift_left: Option<OnClick>,
    pub shift_right: Option<OnClick>,
    pub middle: Option<OnClick>,
}

#[derive(Clone, Debug)]
pub struct OnClick {
    pub requirement: Option<Requirements>,
    pub commands: Actions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    ShiftLeft,
    ShiftRight,
    Middle,
    /// A number key, the off hand key or the drop key.
    Key,
}

impl Clicks {
    /// What a click does. An item with `click_commands` does the same for every click.
    pub fn on(&self, click: Click) -> Option<&OnClick> {
        self.any.as_ref().or(match click {
            Click::Left => self.left.as_ref(),
            Click::Right => self.right.as_ref(),
            Click::ShiftLeft => self.shift_left.as_ref(),
            Click::ShiftRight => self.shift_right.as_ref(),
            Click::Middle => self.middle.as_ref(),
            Click::Key => None,
        })
    }
}

/// Fills the arguments of a menu from the words of a command: the last one takes the rest.
/// `None` when there are too few.
pub fn fill_args(args: &[Arg], words: &[String]) -> Option<BTreeMap<String, String>> {
    if words.len() < args.len() {
        return None;
    }
    let mut out = BTreeMap::new();
    for (i, arg) in args.iter().enumerate() {
        let last = i + 1 == args.len();
        let value = if last {
            words.get(i..)?.join(" ")
        } else {
            words.get(i)?.clone()
        };
        out.insert(arg.name.clone(), value);
    }
    Some(out)
}
