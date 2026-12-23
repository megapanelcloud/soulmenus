//! Reads requirements from a menu file.

use fancy_regex::{Regex, RegexBuilder};

use super::{Check, Compare, ItemTest, Object, Order, Requirements, Test};
use crate::logic::actions;
use crate::logic::expr::Expr;
use crate::logic::markup::Mode;
use crate::logic::template::Template;
use crate::logic::yaml::Node;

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
            Some(list) if list.is_section() => {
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
            _ => {
                node.problem("a section `requirements` is expected; this is never met");
                checks.push(Check::never());
            }
        }
        let minimum = optional_number(node, "minimum_requirements").unwrap_or_else(|| {
            // First, so that `stop_at_success` cannot pass it by.
            checks.insert(0, Check::never());
            Some(0)
        });
        Requirements {
            checks,
            deny: actions::read(node, "deny_commands", mode),
            minimum: minimum.unwrap_or(0),
            stop_at_success: node.bool_of("stop_at_success", false),
        }
    }
}

impl Check {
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

/// The keys every check has.
const COMMON: [&str; 4] = ["type", "optional", "success_commands", "deny_commands"];

/// Reports keys that neither every check nor this type has.
fn only(node: &Node<'_>, keys: &[&str]) {
    node.only(&[&COMMON[..], keys].concat());
}

/// The number at a key that may be left out; `None` when it is there and no number.
fn optional_number<T: std::str::FromStr>(node: &Node<'_>, key: &str) -> Option<Option<T>> {
    match node.get(key) {
        Some(value) => value.number().map(Some),
        None => Some(None),
    }
}

/// A key without which a check is never met.
fn need(node: &Node<'_>, key: &str) -> Option<Template> {
    let text = node.text_of(key);
    if text.is_none() {
        node.problem(format_args!(
            "`{key}` is missing; the requirement is never met"
        ));
    }
    text.map(|t| Template::parse(&t))
}

impl Test {
    /// Reads the keys of a type; reports what is missing or wrong.
    fn read(node: &Node<'_>, kind: &str, mode: Mode) -> Option<Test> {
        // `has permission`, `haspermission` and `has_permission` are the same.
        let joined: String = kind.chars().filter(|c| !matches!(c, ' ' | '_')).collect();
        match joined.as_str() {
            "haspermission" | "hasperm" | "perm" => {
                only(node, &["permission"]);
                Some(Test::Permission(need(node, "permission")?))
            }
            "haspermissions" | "hasperms" | "perms" => permissions(node),
            "hasmoney" | "money" => {
                only(node, &["amount", "placeholder"]);
                let key = if node.get("placeholder").is_some() {
                    "placeholder"
                } else {
                    "amount"
                };
                Some(Test::Money(need(node, key)?))
            }
            "hasexp" | "exp" => {
                only(node, &["amount", "level"]);
                Some(Test::Exp {
                    amount: need(node, "amount")?,
                    levels: node.bool_of("level", false),
                })
            }
            "hasitem" | "item" => Some(Test::Item(Box::new(ItemTest::read(node, mode, &COMMON)))),
            "hasmeta" | "meta" => stored_value(node),
            "isnear" | "near" => near(node),
            "hasephemeralcooldown" | "ephemeralcooldown" => {
                only(node, &["id"]);
                Some(Test::Cooldown(need(node, "id")?))
            }
            "javascript" | "js" | "expression" => expression(node),
            "regexmatches" | "regex" => regex(node),
            "stringlength" => length(node),
            "isobject" => object(node),
            name => comparison(node, name).or_else(|| {
                if !is_comparison(name) {
                    node.problem(format_args!(
                        "the requirement type `{kind}` is unknown; it is never met"
                    ));
                }
                None
            }),
        }
    }
}

fn permissions(node: &Node<'_>) -> Option<Test> {
    only(node, &["permissions", "minimum"]);
    let Some(list) = node.get("permissions") else {
        node.problem("`permissions` is missing; the requirement is never met");
        return None;
    };
    let nodes: Vec<Template> = list.texts().iter().map(|t| Template::parse(t)).collect();
    let minimum = optional_number(node, "minimum")?.unwrap_or(nodes.len());
    Some(Test::Permissions { nodes, minimum })
}

fn stored_value(node: &Node<'_>) -> Option<Test> {
    only(node, &["key", "meta_type", "value"]);
    let kind = node.text_of("meta_type").unwrap_or_default();
    let Some(kind) = crate::logic::meta::Kind::parse(&kind) else {
        node.problem(format_args!(
            "`meta_type` must be one of {}; the requirement is never met",
            crate::logic::meta::Kind::NAMES.join(", ")
        ));
        return None;
    };
    Some(Test::Meta {
        key: need(node, "key")?,
        kind,
        value: need(node, "value")?,
    })
}

fn near(node: &Node<'_>) -> Option<Test> {
    only(node, &["location", "distance"]);
    let location = node.text_of("location").unwrap_or_default();
    let parts: Vec<&str> = location.split(',').map(str::trim).collect();
    let [world, x, y, z] = parts.as_slice() else {
        node.problem("`location` must be `world,x,y,z`; the requirement is never met");
        return None;
    };
    Some(Test::Near {
        world: Template::parse(world),
        at: [x, y, z].map(|t| Template::parse(t)),
        distance: need(node, "distance")?,
    })
}

fn expression(node: &Node<'_>) -> Option<Test> {
    only(node, &["expression"]);
    need(node, "expression")?;
    match Expr::parse(&node.text_of("expression")?) {
        Ok(expression) => Some(Test::Expression(expression)),
        Err(e) => {
            node.problem(format_args!("the expression is never met: {e}"));
            None
        }
    }
}

fn regex(node: &Node<'_>) -> Option<Test> {
    only(node, &["input", "regex"]);
    need(node, "regex")?;
    match compile(&node.text_of("regex")?) {
        Ok(regex) => Some(Test::Matches {
            input: need(node, "input")?,
            regex,
        }),
        Err(e) => {
            node.problem(format_args!("the regex is never met: {e}"));
            None
        }
    }
}

/// Checks run on the thread of a world: a pattern gives up early instead of holding it up.
const BACKTRACK_LIMIT: usize = 10_000;
/// Longer texts are not matched.
const MAX_MATCHED: usize = 4096;

fn compile(pattern: &str) -> Result<Regex, fancy_regex::Error> {
    RegexBuilder::new(pattern)
        .backtrack_limit(BACKTRACK_LIMIT)
        .build()
}

/// Whether the pattern is found in the text; `None` when finding out would take too long.
pub fn found(regex: &Regex, input: &str) -> Option<bool> {
    (input.len() <= MAX_MATCHED).then_some(())?;
    regex.is_match(input).ok()
}

fn length(node: &Node<'_>) -> Option<Test> {
    only(node, &["input", "min", "max"]);
    Some(Test::Length {
        input: need(node, "input")?,
        min: optional_number(node, "min")?.unwrap_or(0),
        max: optional_number(node, "max")?,
    })
}

fn object(node: &Node<'_>) -> Option<Test> {
    only(node, &["input", "object"]);
    let object = match node.text_of("object").unwrap_or_default().as_str() {
        "int" => Object::Int,
        "double" => Object::Double,
        "player" => Object::Player,
        "uuid" => Object::Uuid,
        _ => {
            node.problem(
                "`object` must be int, double, player or uuid; the requirement is never met",
            );
            return None;
        }
    };
    Some(Test::Object {
        input: need(node, "input")?,
        object,
    })
}

/// How a type that compares `input` with `output` does so.
enum How {
    Text(Compare, bool),
    Number(Order),
}

fn how(name: &str) -> Option<How> {
    Some(match name {
        "stringequals" | "equals" => How::Text(Compare::Equals, false),
        "stringequalsignorecase" | "equalsignorecase" => How::Text(Compare::Equals, true),
        "stringcontains" | "contains" => How::Text(Compare::Contains, false),
        "stringcontainsignorecase" | "containsignorecase" => How::Text(Compare::Contains, true),
        "<" | "lessthan" => How::Number(Order::Less),
        "<=" | "lessthanorequalto" => How::Number(Order::LessEqual),
        "==" | "equalto" => How::Number(Order::Equal),
        "!=" | "notequalto" => How::Number(Order::NotEqual),
        ">=" | "greaterthanorequalto" => How::Number(Order::GreaterEqual),
        ">" | "greaterthan" => How::Number(Order::Greater),
        _ => return None,
    })
}

fn is_comparison(name: &str) -> bool {
    how(name).is_some()
}

fn comparison(node: &Node<'_>, name: &str) -> Option<Test> {
    let how = how(name)?;
    only(node, &["input", "output"]);
    let (input, output) = (need(node, "input"), need(node, "output"));
    let (input, output) = (input?, output?);
    Some(match how {
        How::Text(how, ignore_case) => Test::Text {
            input,
            output,
            how,
            ignore_case,
        },
        How::Number(how) => Test::Number { input, output, how },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_that_takes_too_long_is_given_up() {
        let slow = compile(r"^(?=a)(a+)+\1$").unwrap();
        assert_eq!(found(&slow, &format!("{}!", "a".repeat(40))), None);
        let plain = compile("^a+$").unwrap();
        assert_eq!(found(&plain, "aaa"), Some(true));
        assert_eq!(found(&plain, &"a".repeat(MAX_MATCHED + 1)), None);
    }
}
