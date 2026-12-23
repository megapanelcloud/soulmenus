//! The expressions of the `javascript` requirement: the part of JavaScript that menus use to
//! compare values, evaluated by this small interpreter. There are no variables, no loops and no
//! access to the server.
//!
//! An expression is parsed when the menu loads. Placeholders and arguments are values in it,
//! not text pasted into it: what a player is called or typed can change a result, never the
//! expression.

mod eval;
mod parser;
#[cfg(test)]
mod tests;

use std::cell::Cell;

use crate::logic::template::{Template, Values};
use eval::eval;
use parser::{Parser, shorten};

/// Deepest nesting of an expression.
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Undefined,
}

impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::Text(t) => !t.is_empty(),
            Value::Bool(b) => *b,
            Value::Undefined => false,
        }
    }

    pub(super) fn number(&self) -> f64 {
        match self {
            Value::Number(n) => *n,
            Value::Text(t) if t.trim().is_empty() => 0.0,
            Value::Text(t) => t.trim().parse().unwrap_or(f64::NAN),
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Undefined => f64::NAN,
        }
    }

    pub(super) fn text(&self) -> String {
        match self {
            Value::Number(n) => n.to_string(),
            Value::Text(t) => t.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Undefined => "undefined".to_owned(),
        }
    }

    /// A placeholder outside of quotes: a number, `true` or `false` when it reads as one.
    pub(super) fn of(text: String) -> Value {
        match text.trim() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            t if t.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) => t
                .parse()
                .map_or_else(|_| Value::Text(text.clone()), Value::Number),
            _ => Value::Text(text),
        }
    }

    pub(super) fn loosely_equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::Undefined, Value::Undefined) => true,
            _ => self.number() == other.number(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Or,
    And,
    Equal,
    NotEqual,
    Same,
    NotSame,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

const OPERATORS: &[(&str, Op, u8)] = &[
    // The longer ones first: `===` before `==`.
    ("===", Op::Same, 3),
    ("!==", Op::NotSame, 3),
    ("||", Op::Or, 1),
    ("&&", Op::And, 2),
    ("==", Op::Equal, 3),
    ("!=", Op::NotEqual, 3),
    ("<=", Op::LessEqual, 4),
    (">=", Op::GreaterEqual, 4),
    ("<", Op::Less, 4),
    (">", Op::Greater, 4),
    ("+", Op::Add, 5),
    ("-", Op::Subtract, 5),
    ("*", Op::Multiply, 6),
    ("/", Op::Divide, 6),
    ("%", Op::Remainder, 6),
];

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Value(Value),
    /// A quoted string.
    Quoted(Template),
    /// A placeholder or argument outside of quotes.
    Dynamic(Template),
    Not(Box<Node>),
    Negate(Box<Node>),
    Binary(Op, Box<Node>, Box<Node>),
    Choice(Box<Node>, Box<Node>, Box<Node>),
    Length(Box<Node>),
    Method(Box<Node>, Method, Vec<Node>),
    Call(Function, Vec<Node>),
}

macro_rules! names {
    ($kind:ident { $($name:literal => $variant:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum $kind { $($variant),* }
        impl $kind {
            fn find(name: &str) -> Option<$kind> {
                match name { $($name => Some($kind::$variant),)* _ => None }
            }
        }
    };
}

names!(Method {
    "includes" => Includes, "contains" => Contains, "startsWith" => StartsWith,
    "endsWith" => EndsWith, "indexOf" => IndexOf, "toLowerCase" => Lower,
    "toUpperCase" => Upper, "trim" => Trim, "equals" => Equals,
    "equalsIgnoreCase" => EqualsIgnoreCase, "toString" => ToText,
});

names!(Function {
    "Math.min" => Min, "Math.max" => Max, "Math.floor" => Floor, "Math.ceil" => Ceil,
    "Math.round" => Round, "Math.abs" => Abs, "Math.pow" => Pow, "Math.sqrt" => Sqrt,
    "parseInt" => ParseInt, "parseFloat" => ParseFloat, "Number" => Number, "String" => Text,
    "Boolean" => Bool, "isNaN" => IsNan,
});

/// Notes whether a placeholder had no value.
struct Tracked<'v> {
    values: &'v dyn Values,
    missing: Cell<bool>,
}

impl Values for Tracked<'_> {
    fn placeholder(&self, namespace: &str, params: &str) -> Option<String> {
        let value = self.values.placeholder(namespace, params);
        self.missing.set(self.missing.get() || value.is_none());
        value
    }

    fn arg(&self, name: &str) -> Option<String> {
        self.values.arg(name)
    }
}

/// A parsed expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr(Node);

impl Expr {
    pub fn parse(text: &str) -> Result<Expr, String> {
        let mut parser = Parser { rest: text };
        let node = parser.choice(0)?;
        while parser.eat(";") {}
        parser.space();
        if parser.rest.is_empty() {
            Ok(Expr(node))
        } else {
            Err(format!("unexpected `{}`", shorten(parser.rest)))
        }
    }

    /// The value; `None` when it used a placeholder nobody knows. Such a text is no answer:
    /// read as written it would count as true.
    pub fn eval(&self, values: &dyn Values) -> Option<Value> {
        let tracked = Tracked {
            values,
            missing: Cell::new(false),
        };
        let value = eval(&self.0, &tracked);
        (!tracked.missing.get()).then_some(value)
    }
}
