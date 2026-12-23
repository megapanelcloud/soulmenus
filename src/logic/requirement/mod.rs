//! Requirements: what a player must meet to open a menu, see an item or click it.

mod item_test;
mod read;

pub use read::found;
#[cfg(test)]
mod tests;

use fancy_regex::Regex;

use crate::logic::actions::Actions;
use crate::logic::expr::Expr;
use crate::logic::items::ModelData;
use crate::logic::markup::Markup;
use crate::logic::template::Template;

/// A list of requirements with what happens when it is not met.
#[derive(Clone, Debug, Default)]
pub struct Requirements {
    pub checks: Vec<Check>,
    /// Runs when the list as a whole is not met.
    pub deny: Actions,
    /// How many checks must be met.
    pub minimum: usize,
    /// Whether to stop once enough are met.
    pub stop_at_success: bool,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub test: Test,
    /// The type was written with `!`.
    pub negate: bool,
    pub optional: bool,
    pub success: Actions,
    pub deny: Actions,
}

#[derive(Clone, Debug)]
pub enum Test {
    /// A check that could not be read.
    Never,
    Permission(Template),
    Permissions {
        nodes: Vec<Template>,
        minimum: usize,
    },
    Money(Template),
    Exp {
        amount: Template,
        levels: bool,
    },
    Item(Box<ItemTest>),
    Meta {
        key: Template,
        kind: crate::logic::meta::Kind,
        value: Template,
    },
    Near {
        world: Template,
        at: [Template; 3],
        distance: Template,
    },
    Cooldown(Template),
    Expression(Expr),
    Text {
        input: Template,
        output: Template,
        how: Compare,
        ignore_case: bool,
    },
    Number {
        input: Template,
        output: Template,
        how: Order,
    },
    Matches {
        input: Template,
        regex: Regex,
    },
    Length {
        input: Template,
        min: usize,
        max: Option<usize>,
    },
    Object {
        input: Template,
        object: Object,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Equals,
    Contains,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Less,
    LessEqual,
    Equal,
    NotEqual,
    GreaterEqual,
    Greater,
}

impl Order {
    pub fn holds(self, a: f64, b: f64) -> bool {
        match self {
            Order::Less => a < b,
            Order::LessEqual => a <= b,
            Order::Equal => a == b,
            Order::NotEqual => a != b,
            Order::GreaterEqual => a >= b,
            Order::Greater => a > b,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Object {
    Int,
    Double,
    Player,
    Uuid,
}

/// What a stack must be to count for `has item`.
#[derive(Clone, Debug, Default)]
pub struct ItemTest {
    pub material: Option<Template>,
    pub amount: Option<Template>,
    pub damage: Option<Template>,
    pub model_data: Option<Template>,
    pub model: ModelData,
    pub name: Option<Markup>,
    pub name_contains: bool,
    pub name_ignore_case: bool,
    pub lore: Vec<Markup>,
    pub lore_contains: bool,
    pub lore_ignore_case: bool,
    /// Only items without a name, lore and model data of their own.
    pub strict: bool,
    /// Search the armour slots, too.
    pub armor: bool,
    /// Search the off hand, too.
    pub offhand: bool,
}

impl Requirements {
    /// Whether it is met. `test` answers one check (without its `!`), `run` runs the commands
    /// of the checks. The commands of the list itself are the caller's.
    pub fn met(
        &self,
        mut test: impl FnMut(&Test) -> Option<bool>,
        mut run: impl FnMut(&Actions),
    ) -> bool {
        let mut met = 0;
        for check in &self.checks {
            // `None`: it cannot be answered, which is neither met nor met by its opposite.
            if !matches!(check.test, Test::Never)
                && test(&check.test).is_some_and(|answer| answer != check.negate)
            {
                met += 1;
                run(&check.success);
                if self.stop_at_success && met >= self.minimum {
                    return true;
                }
            } else {
                run(&check.deny);
                if !check.optional {
                    return false;
                }
            }
        }
        met >= self.minimum
    }
}

impl Check {
    pub(super) fn never() -> Check {
        Check {
            test: Test::Never,
            negate: false,
            optional: false,
            success: Actions::default(),
            deny: Actions::default(),
        }
    }
}

/// Compares two texts as a check asks.
pub fn compare(how: Compare, ignore_case: bool, input: &str, output: &str) -> bool {
    let fold = |s: &str| {
        if ignore_case {
            s.to_lowercase()
        } else {
            s.to_owned()
        }
    };
    let (input, output) = (fold(input), fold(output));
    match how {
        Compare::Equals => input == output,
        Compare::Contains => input.contains(&output),
    }
}
