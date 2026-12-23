//! Values menus keep with a player (`[meta] set coins INTEGER 5`): persistent data of the
//! player, saved with it by the server.

use std::collections::BTreeMap;

use soulshale_plugin::abi::data_type;
use soulshale_plugin::{DataHolder, Result};

/// The types of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Integer,
    Long,
    Double,
    Text,
    Bool,
}

impl Kind {
    pub const NAMES: [&'static str; 5] = ["INTEGER", "LONG", "DOUBLE", "STRING", "BOOLEAN"];

    pub fn parse(name: &str) -> Option<Kind> {
        match name.to_ascii_uppercase().as_str() {
            "INTEGER" => Some(Kind::Integer),
            "LONG" => Some(Kind::Long),
            "DOUBLE" => Some(Kind::Double),
            "STRING" => Some(Kind::Text),
            "BOOLEAN" => Some(Kind::Bool),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Integer => "INTEGER",
            Kind::Long => "LONG",
            Kind::Double => "DOUBLE",
            Kind::Text => "STRING",
            Kind::Bool => "BOOLEAN",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Integer(i32),
    Long(i64),
    Double(f64),
    Text(String),
    Bool(bool),
}

impl Value {
    pub fn parse(kind: Kind, text: &str) -> Option<Value> {
        let word = text.trim();
        Some(match kind {
            Kind::Integer => Value::Integer(word.parse().ok()?),
            Kind::Long => Value::Long(word.parse().ok()?),
            Kind::Double => Value::Double(word.parse().ok().filter(|n: &f64| n.is_finite())?),
            Kind::Text => Value::Text(text.to_owned()),
            Kind::Bool => Value::Bool(word.to_ascii_lowercase().parse().ok()?),
        })
    }

    pub fn kind(&self) -> Kind {
        match self {
            Value::Integer(_) => Kind::Integer,
            Value::Long(_) => Kind::Long,
            Value::Double(_) => Kind::Double,
            Value::Text(_) => Kind::Text,
            Value::Bool(_) => Kind::Bool,
        }
    }

    /// Whether it meets an expected value: at least that number, or the same text.
    pub fn meets(&self, expected: &str) -> bool {
        match (self, Value::parse(self.kind(), expected)) {
            (Value::Integer(a), Some(Value::Integer(b))) => *a >= b,
            (Value::Long(a), Some(Value::Long(b))) => *a >= b,
            (Value::Double(a), Some(Value::Double(b))) => *a >= b,
            (Value::Text(a), _) => a.to_lowercase() == expected.to_lowercase(),
            (Value::Bool(a), Some(Value::Bool(b))) => *a == b,
            _ => false,
        }
    }

    fn plus(&self, other: &Value, sign: i8) -> Option<Value> {
        Some(match (self, other) {
            (Value::Integer(a), Value::Integer(b)) => Value::Integer(if sign < 0 {
                a.saturating_sub(*b)
            } else {
                a.saturating_add(*b)
            }),
            (Value::Long(a), Value::Long(b)) => Value::Long(if sign < 0 {
                a.saturating_sub(*b)
            } else {
                a.saturating_add(*b)
            }),
            (Value::Double(a), Value::Double(b)) => Value::Double(a + f64::from(sign) * b),
            _ => return None,
        })
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Integer(n) => n.fmt(f),
            Value::Long(n) => n.fmt(f),
            // `5.0` as Java shows it, so that menus moved from Paper compare the same.
            Value::Double(n) => write!(f, "{n:?}"),
            Value::Text(t) => f.write_str(t),
            Value::Bool(b) => b.fmt(f),
        }
    }
}

/// A key with its namespace; without one, the plugin's.
pub fn key(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let (namespace, path) = text.split_once(':').unwrap_or(("soulmenus", &text));
    let valid = |s: &str, more: &[u8]| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_-.".contains(&b)
                    || more.contains(&b)
            })
    };
    (valid(namespace, b"") && valid(path, b"/")).then(|| format!("{namespace}:{path}"))
}

/// A change of a value, as actions and commands write it.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Set(Value),
    Remove,
    Add(Value),
    Subtract(Value),
    Switch,
}

impl Change {
    /// Reads `<set|remove|add|subtract|switch> <key> [type] [value]`.
    pub fn parse(text: &str) -> std::result::Result<(String, Change), String> {
        // The value is the rest of the line, whatever blanks it has.
        let mut rest = text.trim();
        let mut word = || {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            rest = after.trim_start();
            word
        };
        let action = word().to_ascii_lowercase();
        let name = word();
        let key = key(name).ok_or_else(|| format!("`{name}` is no valid key"))?;
        let change = match action.as_str() {
            "remove" => Change::Remove,
            "switch" => Change::Switch,
            "set" | "add" | "subtract" => {
                let kind = word();
                let kind = Kind::parse(kind).ok_or_else(|| {
                    format!("`{kind}` is no type; use one of {}", Kind::NAMES.join(", "))
                })?;
                let text = rest;
                let value = Value::parse(kind, text)
                    .ok_or_else(|| format!("`{text}` is no {}", kind.name()))?;
                match action.as_str() {
                    "set" => Change::Set(value),
                    _ if matches!(kind, Kind::Text | Kind::Bool) => {
                        return Err(format!("{} is no number type", kind.name()));
                    }
                    "add" => Change::Add(value),
                    _ => Change::Subtract(value),
                }
            }
            _ => {
                return Err(format!(
                    "`{action}` is unknown; use set, remove, add, subtract or switch"
                ));
            }
        };
        Ok((key, change))
    }

    /// The value after the change (`None`: removed), or why it does not go.
    pub fn apply(&self, now: Option<&Value>) -> std::result::Result<Option<Value>, String> {
        let other_type = |now: &Value| {
            format!(
                "the value is a {}; remove it to change its type",
                now.kind().name()
            )
        };
        match (self, now) {
            (Change::Remove, _) => Ok(None),
            (Change::Switch, None) => Ok(Some(Value::Bool(true))),
            (Change::Switch, Some(Value::Bool(b))) => Ok(Some(Value::Bool(!b))),
            (Change::Switch, Some(now)) => Err(other_type(now)),
            (Change::Set(v) | Change::Add(v) | Change::Subtract(v), Some(now))
                if v.kind() != now.kind() =>
            {
                Err(other_type(now))
            }
            (Change::Set(v) | Change::Add(v), None) | (Change::Set(v), Some(_)) => {
                Ok(Some(v.clone()))
            }
            (Change::Add(v), Some(now)) => Ok(now.plus(v, 1)),
            (Change::Subtract(v), now) => {
                let zero = Value::parse(v.kind(), "0");
                Ok(now.or(zero.as_ref()).and_then(|n| n.plus(v, -1)))
            }
        }
    }
}

/// The values of a player.
pub type Values = BTreeMap<String, Value>;

/// Reads the values of a player's persistent data that have one of our types.
pub fn read_all(holder: &impl DataHolder) -> Result<Values> {
    let mut out = Values::new();
    for key in holder.data_keys()? {
        if let Some(value) = read(holder, &key)? {
            out.insert(key, value);
        }
    }
    Ok(out)
}

pub fn read(holder: &impl DataHolder, key: &str) -> Result<Option<Value>> {
    let Some((kind, _)) = holder.data(key)? else {
        return Ok(None);
    };
    Ok(match kind {
        data_type::INT => holder.get_data(key)?.map(Value::Integer),
        data_type::LONG => holder.get_data(key)?.map(Value::Long),
        data_type::DOUBLE => holder.get_data(key)?.map(Value::Double),
        data_type::STRING => holder.get_data(key)?.map(Value::Text),
        data_type::BYTE => holder.get_data(key)?.map(Value::Bool),
        _ => None,
    })
}

pub fn write(holder: &impl DataHolder, key: &str, value: Option<&Value>) -> Result<()> {
    match value {
        None => holder.remove_data(key),
        Some(Value::Integer(n)) => holder.put_data(key, *n),
        Some(Value::Long(n)) => holder.put_data(key, *n),
        Some(Value::Double(n)) => holder.put_data(key, *n),
        Some(Value::Text(t)) => holder.put_data(key, t.clone()),
        Some(Value::Bool(b)) => holder.put_data(key, *b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(text: &str, now: Option<Value>) -> std::result::Result<Option<Value>, String> {
        Change::parse(text).and_then(|(_, c)| c.apply(now.as_ref()))
    }

    #[test]
    fn keys_get_the_plugins_namespace() {
        assert_eq!(key("Coins").as_deref(), Some("soulmenus:coins"));
        assert_eq!(key("shop:a/b").as_deref(), Some("shop:a/b"));
        for bad in ["", "a b", ":", "a:", "ä"] {
            assert_eq!(key(bad), None, "{bad}");
        }
    }

    #[test]
    fn values_change() {
        assert_eq!(change("set a INTEGER 5", None), Ok(Some(Value::Integer(5))));
        assert_eq!(
            change("add a integer 5", Some(Value::Integer(2))),
            Ok(Some(Value::Integer(7)))
        );
        assert_eq!(change("subtract a LONG 5", None), Ok(Some(Value::Long(-5))));
        assert_eq!(
            change("add a INTEGER 1", Some(Value::Integer(i32::MAX))),
            Ok(Some(Value::Integer(i32::MAX)))
        );
        assert_eq!(change("switch a", None), Ok(Some(Value::Bool(true))));
        assert_eq!(
            change("switch a", Some(Value::Bool(true))),
            Ok(Some(Value::Bool(false)))
        );
        assert_eq!(change("remove a", Some(Value::Long(1))), Ok(None));
        assert_eq!(
            change("set  a STRING two  words", None),
            Ok(Some(Value::Text("two  words".into())))
        );
    }

    #[test]
    fn mistakes_change_nothing() {
        assert!(change("set a INTEGER x", None).is_err());
        assert!(change("set a WORD x", None).is_err());
        assert!(change("add a STRING x", None).is_err());
        assert!(change("drop a", None).is_err());
        assert!(change("set", None).is_err());
        assert!(change("add a INTEGER 1", Some(Value::Text("x".into()))).is_err());
        assert!(change("switch a", Some(Value::Integer(1))).is_err());
    }

    #[test]
    fn requirements_compare_by_type() {
        assert!(Value::Integer(5).meets("5"));
        assert!(!Value::Integer(5).meets("6"));
        assert!(!Value::Integer(5).meets("x"));
        assert!(Value::Text("Red".into()).meets("red"));
        assert!(Value::Bool(true).meets("TRUE"));
        assert_eq!(Value::Double(5.0).to_string(), "5.0");
    }
}
