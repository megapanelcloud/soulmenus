//! Requirements: what a player must meet to open a menu, see an item or click it.

use fancy_regex::Regex;

use crate::actions::{self, Actions};
use crate::expr::Expr;
use crate::item::ModelData;
use crate::markup::{Markup, Mode};
use crate::template::Template;
use crate::yaml::Node;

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
        kind: crate::meta::Kind,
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
    /// Reads `<type>_requirement`.
    pub fn read(node: &Node<'_>, mode: Mode) -> Requirements {
        node.only(&[
            "requirements",
            "deny_commands",
            "minimum_requirements",
            "stop_at_success",
        ]);
        let mut checks = Vec::new();
        match node.get("requirements") {
            Some(list) => {
                for (_, entry) in list.entries() {
                    if entry.is_section() {
                        // A check that cannot be read is never met: a typo must not open
                        // what it was to protect.
                        checks.push(Check::read(&entry, mode).unwrap_or_else(Check::never));
                    } else {
                        entry.problem("a requirement with a `type` is expected");
                        checks.push(Check::never());
                    }
                }
            }
            None => node.problem("`requirements` is missing, so everybody meets it"),
        }
        Requirements {
            checks,
            deny: actions::read(node, "deny_commands", mode),
            minimum: node
                .get("minimum_requirements")
                .and_then(|n| n.number())
                .unwrap_or(0),
            stop_at_success: node.bool_of("stop_at_success", false),
        }
    }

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
            if test(&check.test).is_some_and(|answer| answer != check.negate) {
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
    fn never() -> Check {
        Check {
            test: Test::Permissions {
                nodes: Vec::new(),
                minimum: usize::MAX,
            },
            negate: false,
            optional: false,
            success: Actions::default(),
            deny: Actions::default(),
        }
    }

    fn read(node: &Node<'_>, mode: Mode) -> Option<Check> {
        let Some(kind) = node.text_of("type") else {
            node.problem("`type` is missing; the requirement is never met");
            return None;
        };
        let kind = kind.trim().to_lowercase();
        let (negate, name) = match kind.strip_prefix('!') {
            // `!=` is a type of its own.
            Some(name) if name != "=" => (true, name.trim()),
            _ => (false, kind.as_str()),
        };
        let (negate, name) = match name {
            "does not have item" => (!negate, "has item"),
            name => (negate, name),
        };
        let test = Test::read(node, name, mode)?;
        Some(Check {
            test,
            negate,
            optional: node.bool_of("optional", false),
            success: actions::read(node, "success_commands", mode),
            deny: actions::read(node, "deny_commands", mode),
        })
    }
}

impl Test {
    /// Reads the keys of a type; reports what is missing or wrong.
    fn read(node: &Node<'_>, kind: &str, mode: Mode) -> Option<Test> {
        const COMMON: [&str; 4] = ["type", "optional", "success_commands", "deny_commands"];
        let only = |keys: &[&str]| node.only(&[&COMMON[..], keys].concat());
        let need = |key: &str| {
            let text = node.text_of(key);
            if text.is_none() {
                node.problem(format_args!(
                    "`{key}` is missing; the requirement is never met"
                ));
            }
            text.map(|t| Template::parse(&t))
        };
        let text = |how, ignore_case| {
            only(&["input", "output"]);
            Some(Test::Text {
                input: need("input")?,
                output: need("output")?,
                how,
                ignore_case,
            })
        };
        let number = |how| {
            only(&["input", "output"]);
            Some(Test::Number {
                input: need("input")?,
                output: need("output")?,
                how,
            })
        };
        // `has permission`, `haspermission` and `has_permission` are the same.
        let joined: String = kind.chars().filter(|c| !matches!(c, ' ' | '_')).collect();
        match joined.as_str() {
            "haspermission" | "hasperm" | "perm" => {
                only(&["permission"]);
                Some(Test::Permission(need("permission")?))
            }
            "haspermissions" | "hasperms" | "perms" => {
                only(&["permissions", "minimum"]);
                let Some(list) = node.get("permissions") else {
                    node.problem("`permissions` is missing; the requirement is never met");
                    return None;
                };
                let nodes: Vec<Template> =
                    list.texts().iter().map(|t| Template::parse(t)).collect();
                let minimum = node
                    .get("minimum")
                    .and_then(|n| n.number())
                    .unwrap_or(nodes.len());
                Some(Test::Permissions { nodes, minimum })
            }
            "hasmoney" | "money" => {
                only(&["amount", "placeholder"]);
                let key = if node.get("placeholder").is_some() {
                    "placeholder"
                } else {
                    "amount"
                };
                Some(Test::Money(need(key)?))
            }
            "hasexp" | "exp" => {
                only(&["amount", "level"]);
                Some(Test::Exp {
                    amount: need("amount")?,
                    levels: node.bool_of("level", false),
                })
            }
            "hasitem" | "item" => Some(Test::Item(Box::new(ItemTest::read(node, mode, &COMMON)))),
            "hasmeta" | "meta" => {
                only(&["key", "meta_type", "value"]);
                let kind = node.text_of("meta_type").unwrap_or_default();
                let Some(kind) = crate::meta::Kind::parse(&kind) else {
                    node.problem(format_args!(
                        "`meta_type` must be one of {}; the requirement is never met",
                        crate::meta::Kind::NAMES.join(", ")
                    ));
                    return None;
                };
                Some(Test::Meta {
                    key: need("key")?,
                    kind,
                    value: need("value")?,
                })
            }
            "isnear" | "near" => {
                only(&["location", "distance"]);
                let location = node.text_of("location").unwrap_or_default();
                let parts: Vec<&str> = location.split(',').map(str::trim).collect();
                let [world, x, y, z] = parts.as_slice() else {
                    node.problem("`location` must be `world,x,y,z`; the requirement is never met");
                    return None;
                };
                Some(Test::Near {
                    world: Template::parse(world),
                    at: [x, y, z].map(|t| Template::parse(t)),
                    distance: need("distance")?,
                })
            }
            "hasephemeralcooldown" | "ephemeralcooldown" => {
                only(&["id"]);
                Some(Test::Cooldown(need("id")?))
            }
            "javascript" | "js" | "expression" => {
                only(&["expression"]);
                need("expression")?;
                match Expr::parse(&node.text_of("expression")?) {
                    Ok(expression) => Some(Test::Expression(expression)),
                    Err(e) => {
                        node.problem(format_args!("the expression is never met: {e}"));
                        None
                    }
                }
            }
            "stringequals" | "equals" => text(Compare::Equals, false),
            "stringequalsignorecase" | "equalsignorecase" => text(Compare::Equals, true),
            "stringcontains" | "contains" => text(Compare::Contains, false),
            "stringcontainsignorecase" | "containsignorecase" => text(Compare::Contains, true),
            "<" | "lessthan" => number(Order::Less),
            "<=" | "lessthanorequalto" => number(Order::LessEqual),
            "==" | "equalto" => number(Order::Equal),
            "!=" | "notequalto" => number(Order::NotEqual),
            ">=" | "greaterthanorequalto" => number(Order::GreaterEqual),
            ">" | "greaterthan" => number(Order::Greater),
            "regexmatches" | "regex" => {
                only(&["input", "regex"]);
                need("regex")?;
                match Regex::new(&node.text_of("regex")?) {
                    Ok(regex) => Some(Test::Matches {
                        input: need("input")?,
                        regex,
                    }),
                    Err(e) => {
                        node.problem(format_args!("the regex is never met: {e}"));
                        None
                    }
                }
            }
            "stringlength" => {
                only(&["input", "min", "max"]);
                Some(Test::Length {
                    input: need("input")?,
                    min: node.get("min").and_then(|n| n.number()).unwrap_or(0),
                    max: node.get("max").and_then(|n| n.number()),
                })
            }
            "isobject" => {
                only(&["input", "object"]);
                let object = match node.text_of("object").unwrap_or_default().as_str() {
                    "int" => Object::Int,
                    "double" => Object::Double,
                    "player" => Object::Player,
                    "uuid" => Object::Uuid,
                    _ => {
                        node.problem("`object` must be int, double, player or uuid; the requirement is never met");
                        return None;
                    }
                };
                Some(Test::Object {
                    input: need("input")?,
                    object,
                })
            }
            _ => {
                node.problem(format_args!(
                    "the requirement type `{kind}` is unknown; it is never met"
                ));
                None
            }
        }
    }
}

impl ItemTest {
    fn read(node: &Node<'_>, mode: Mode, common: &[&str]) -> ItemTest {
        node.only(
            &[
                common,
                &[
                    "material",
                    "amount",
                    "data",
                    "durability",
                    "damage",
                    "name",
                    "lore",
                    "strict",
                    "armor",
                    "offhand",
                    "model_data",
                    "modeldata",
                    "model_data_component",
                    "name_contains",
                    "name_ignorecase",
                    "lore_contains",
                    "lore_ignorecase",
                ],
            ]
            .concat(),
        );
        let template = |key: &str| Some(Template::parse(&node.text_of(key)?));
        ItemTest {
            material: template("material"),
            amount: template("amount"),
            damage: template("damage")
                .or_else(|| template("durability"))
                .or_else(|| template("data")),
            model_data: template("model_data").or_else(|| template("modeldata")),
            model: node
                .get("model_data_component")
                .map(|n| ModelData::read(&n))
                .unwrap_or_default(),
            name: node.text_of("name").map(|t| Markup::parse(&t, mode)),
            name_contains: node.bool_of("name_contains", false),
            name_ignore_case: node.bool_of("name_ignorecase", false),
            lore: node
                .get("lore")
                .map(|n| n.texts())
                .unwrap_or_default()
                .iter()
                .map(|t| Markup::parse(t, mode))
                .collect(),
            lore_contains: node.bool_of("lore_contains", false),
            lore_ignore_case: node.bool_of("lore_ignorecase", false),
            strict: node.bool_of("strict", false),
            armor: node.bool_of("armor", false),
            offhand: node.bool_of("offhand", false),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::{self, Problems};

    fn read(text: &str) -> (Requirements, Vec<String>) {
        let file = yaml::parse(text).unwrap();
        let problems = Problems::default();
        let list = Requirements::read(&Node::root(&file, &problems), Mode::Auto);
        (list, problems.into_list())
    }

    /// Checks named by their permission: `yes` is met, `no` is not, `?` cannot be answered.
    fn met(text: &str) -> (bool, usize) {
        let (list, problems) = read(text);
        assert_eq!(problems, Vec::<String>::new());
        let mut ran = 0;
        let met = list.met(
            |test| match test {
                Test::Permission(node) => match node.as_static() {
                    Some("yes") => Some(true),
                    Some("no") => Some(false),
                    _ => None,
                },
                _ => panic!("{test:?}"),
            },
            |actions| ran += actions.len(),
        );
        (met, ran)
    }

    fn list(checks: &[(&str, &str)], more: &str) -> String {
        let mut out = String::from("requirements:\n");
        for (i, (kind, node)) in checks.iter().enumerate() {
            out.push_str(&format!(
                "  r{i}:\n    type: '{kind}'\n    permission: '{node}'\n    \
                 success_commands: ['[close]']\n    deny_commands: ['[close]', '[close]']\n"
            ));
            if node.is_empty() {
                panic!("no node");
            }
        }
        out + more
    }

    #[test]
    fn all_must_be_met() {
        assert_eq!(
            met(&list(&[("perm", "yes"), ("!perm", "no")], "")),
            (true, 2)
        );
        // The first that is not met ends it.
        assert_eq!(
            met(&list(&[("perm", "no"), ("perm", "yes")], "")),
            (false, 2)
        );
    }

    #[test]
    fn unanswerable_checks_are_never_met() {
        assert!(!met(&list(&[("perm", "?")], "")).0);
        assert!(!met(&list(&[("!perm", "?")], "")).0);
    }

    #[test]
    fn a_minimum_of_optional_ones() {
        let checks = list(&[("perm", "no"), ("perm", "yes"), ("perm", "yes")], "")
            .replace("    success", "    optional: true\n    success");
        assert!(met(&checks).0);
        assert!(met(&format!("{checks}minimum_requirements: 2\n")).0);
        assert!(!met(&format!("{checks}minimum_requirements: 3\n")).0);
        // Two denied commands, one success, then it stops.
        let stop = format!("{checks}minimum_requirements: 1\nstop_at_success: true\n");
        assert_eq!(met(&stop), (true, 3));
    }

    #[test]
    fn every_type_is_read() {
        let (list, problems) = read(
            "requirements:\n\
             \x20 a: {type: has permissions, permissions: [a, b], minimum: 1}\n\
             \x20 b: {type: has money, amount: 5}\n\
             \x20 c: {type: '!has money', placeholder: '%a_b%'}\n\
             \x20 d: {type: has exp, amount: 5, level: true}\n\
             \x20 e: {type: has item, material: STONE, amount: 2, name: x, lore: [a], strict: true}\n\
             \x20 f: {type: has meta, key: k, meta_type: integer, value: 5}\n\
             \x20 g: {type: is near, location: 'world, 1, 2, 3', distance: 5}\n\
             \x20 h: {type: '!has ephemeral cooldown', id: daily}\n\
             \x20 i: {type: javascript, expression: '1 < 2'}\n\
             \x20 j: {type: string equals ignorecase, input: a, output: A}\n\
             \x20 k: {type: '!string contains', input: a, output: b}\n\
             \x20 l: {type: '>=', input: 1, output: 0}\n\
             \x20 m: {type: '!=', input: 1, output: 0}\n\
             \x20 n: {type: regex matches, input: a, regex: '^(?!b)'}\n\
             \x20 o: {type: string length, input: a, min: 1}\n\
             \x20 p: {type: is object, input: 5, object: int}\n\
             \x20 q: {type: does not have item, material: AIR}\n",
        );
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(list.checks.len(), 17);
        let negated: Vec<usize> = (0..17).filter(|i| list.checks[*i].negate).collect();
        assert_eq!(negated, [2, 7, 10, 16]);
        assert!(matches!(
            list.checks[12].test,
            Test::Number {
                how: Order::NotEqual,
                ..
            }
        ));
    }

    #[test]
    fn broken_ones_never_let_anybody_through() {
        let (list, problems) = read(
            "requirements:\n\
             \x20 a: {type: has permisson, permission: x}\n\
             \x20 b: {type: has permission}\n\
             \x20 c: {type: javascript, expression: '1 <'}\n\
             \x20 d: {type: regex, input: a, regex: '('}\n\
             \x20 e: {permission: x}\n\
             \x20 f: 5\n",
        );
        assert_eq!(problems.len(), 6, "{problems:?}");
        assert_eq!(list.checks.len(), 6);
        for check in &list.checks {
            assert!(
                matches!(
                    check.test,
                    Test::Permissions {
                        minimum: usize::MAX,
                        ..
                    }
                ) && !check.negate
                    && !check.optional
            );
        }
    }

    #[test]
    fn texts_and_numbers_compare() {
        assert!(compare(Compare::Equals, true, "ÄB", "äb"));
        assert!(!compare(Compare::Equals, false, "AB", "ab"));
        assert!(compare(Compare::Contains, false, "abc", "bc"));
        assert!(Order::LessEqual.holds(1.0, 1.0));
        assert!(!Order::Equal.holds(f64::NAN, f64::NAN));
    }
}
