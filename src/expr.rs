//! The expressions of the `javascript` requirement: the part of JavaScript that menus use to
//! compare values, evaluated by this small interpreter. There are no variables, no loops and no
//! access to the server.
//!
//! An expression is parsed when the menu loads. Placeholders and arguments are values in it,
//! not text pasted into it: what a player is called or typed can change a result, never the
//! expression.

use crate::template::{Template, Values, argument_at, placeholder_at};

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

    fn number(&self) -> f64 {
        match self {
            Value::Number(n) => *n,
            Value::Text(t) if t.trim().is_empty() => 0.0,
            Value::Text(t) => t.trim().parse().unwrap_or(f64::NAN),
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Undefined => f64::NAN,
        }
    }

    fn text(&self) -> String {
        match self {
            Value::Number(n) => n.to_string(),
            Value::Text(t) => t.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Undefined => "undefined".to_owned(),
        }
    }

    /// A placeholder outside of quotes: a number, `true` or `false` when it reads as one.
    fn of(text: String) -> Value {
        match text.trim() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            t if t.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) => t
                .parse()
                .map_or_else(|_| Value::Text(text.clone()), Value::Number),
            _ => Value::Text(text),
        }
    }

    fn loosely_equals(&self, other: &Value) -> bool {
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

    pub fn eval(&self, values: &dyn Values) -> Value {
        eval(&self.0, values)
    }
}

fn shorten(text: &str) -> String {
    text.chars().take(20).collect()
}

struct Parser<'t> {
    rest: &'t str,
}

impl<'t> Parser<'t> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start();
    }

    fn eat(&mut self, token: &str) -> bool {
        self.space();
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn need(&mut self, token: &str) -> Result<(), String> {
        if self.eat(token) {
            Ok(())
        } else if self.rest.is_empty() {
            Err(format!("`{token}` is missing at the end"))
        } else {
            Err(format!(
                "`{token}` is missing before `{}`",
                shorten(self.rest)
            ))
        }
    }

    fn choice(&mut self, depth: usize) -> Result<Node, String> {
        if depth > MAX_DEPTH {
            return Err("it is nested too deeply".to_owned());
        }
        let test = self.binary(1, depth)?;
        if !self.eat("?") {
            return Ok(test);
        }
        let yes = self.choice(depth + 1)?;
        self.need(":")?;
        let no = self.choice(depth + 1)?;
        Ok(Node::Choice(Box::new(test), Box::new(yes), Box::new(no)))
    }

    fn binary(&mut self, least: u8, depth: usize) -> Result<Node, String> {
        let mut left = self.unary(depth)?;
        // A long chain nests to the left; its length counts as depth.
        let mut chain = depth;
        while let Some((token, op, power)) = self.operator(least) {
            chain += 1;
            if chain > MAX_DEPTH {
                return Err("it is too long".to_owned());
            }
            self.eat(token);
            let right = self.binary(power + 1, chain)?;
            left = Node::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn operator(&mut self, least: u8) -> Option<(&'static str, Op, u8)> {
        self.space();
        OPERATORS
            .iter()
            .find(|(token, ..)| self.rest.starts_with(token))
            .copied()
            .filter(|(_, _, power)| *power >= least)
    }

    fn unary(&mut self, depth: usize) -> Result<Node, String> {
        if depth > MAX_DEPTH {
            return Err("it is nested too deeply".to_owned());
        }
        if self.eat("!") {
            return Ok(Node::Not(Box::new(self.unary(depth + 1)?)));
        }
        if self.eat("-") {
            return Ok(Node::Negate(Box::new(self.unary(depth + 1)?)));
        }
        if self.eat("+") {
            let value = self.unary(depth + 1)?;
            return Ok(Node::Call(Function::Number, vec![value]));
        }
        let mut node = self.primary(depth)?;
        while self.eat(".") {
            let name = self.word();
            if name == "length" {
                node = Node::Length(Box::new(node));
                continue;
            }
            let method = Method::find(name).ok_or_else(|| format!("unknown method `{name}`"))?;
            self.need("(")?;
            node = Node::Method(Box::new(node), method, self.arguments(depth)?);
        }
        Ok(node)
    }

    fn primary(&mut self, depth: usize) -> Result<Node, String> {
        self.space();
        let first = self
            .rest
            .chars()
            .next()
            .ok_or_else(|| "a value is missing at the end".to_owned())?;
        let after = self.rest.get(first.len_utf8()..).unwrap_or_default();
        match first {
            '(' => {
                self.rest = after;
                let node = self.choice(depth + 1)?;
                self.need(")")?;
                Ok(node)
            }
            '"' | '\'' | '`' => self.quoted(first, after),
            '%' | '{' => {
                let inner = if first == '%' {
                    placeholder_at(after)
                } else {
                    argument_at(after)
                };
                let inner = inner.ok_or_else(|| format!("unexpected `{}`", shorten(self.rest)))?;
                let (token, rest) = self.rest.split_at(inner.len() + 2);
                self.rest = rest;
                Ok(Node::Dynamic(Template::parse(token)))
            }
            c if c.is_ascii_digit() || c == '.' => {
                let end = self
                    .rest
                    .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .unwrap_or(self.rest.len());
                let (number, rest) = self.rest.split_at(end);
                self.rest = rest;
                number
                    .parse()
                    .map(|n| Node::Value(Value::Number(n)))
                    .map_err(|_| format!("`{number}` is no number"))
            }
            c if c.is_alphabetic() || c == '_' => self.named(depth),
            _ => Err(format!("unexpected `{}`", shorten(self.rest))),
        }
    }

    fn quoted(&mut self, quote: char, after: &'t str) -> Result<Node, String> {
        let mut text = String::new();
        let mut chars = after.char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                c if c == quote => {
                    self.rest = after.get(at + 1..).unwrap_or_default();
                    return Ok(Node::Quoted(Template::parse(&text)));
                }
                '\\' => match chars.next() {
                    Some((_, 'n')) => text.push('\n'),
                    Some((_, c)) => text.push(c),
                    None => break,
                },
                c => text.push(c),
            }
        }
        Err(format!("the closing {quote} of a text is missing"))
    }

    fn named(&mut self, depth: usize) -> Result<Node, String> {
        let mut name = self.word().to_owned();
        match name.as_str() {
            "true" => return Ok(Node::Value(Value::Bool(true))),
            "false" => return Ok(Node::Value(Value::Bool(false))),
            "null" | "undefined" => return Ok(Node::Value(Value::Undefined)),
            "Math" if self.eat(".") => name = format!("Math.{}", self.word()),
            _ => {}
        }
        let function = Function::find(&name)
            .ok_or_else(|| format!("unknown name `{name}` (texts need quotes)"))?;
        self.need("(")?;
        Ok(Node::Call(function, self.arguments(depth)?))
    }

    fn arguments(&mut self, depth: usize) -> Result<Vec<Node>, String> {
        let mut out = Vec::new();
        if self.eat(")") {
            return Ok(out);
        }
        loop {
            out.push(self.choice(depth + 1)?);
            if !self.eat(",") {
                self.need(")")?;
                return Ok(out);
            }
        }
    }

    fn word(&mut self) -> &'t str {
        self.space();
        let end = self
            .rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }
}

fn eval(node: &Node, values: &dyn Values) -> Value {
    match node {
        Node::Value(value) => value.clone(),
        Node::Quoted(text) => Value::Text(text.render(values)),
        Node::Dynamic(text) => Value::of(text.render(values)),
        Node::Not(value) => Value::Bool(!eval(value, values).truthy()),
        Node::Negate(value) => Value::Number(-eval(value, values).number()),
        Node::Choice(test, yes, no) => {
            eval(if eval(test, values).truthy() { yes } else { no }, values)
        }
        Node::Binary(Op::Or, a, b) => {
            let a = eval(a, values);
            if a.truthy() { a } else { eval(b, values) }
        }
        Node::Binary(Op::And, a, b) => {
            let a = eval(a, values);
            if a.truthy() { eval(b, values) } else { a }
        }
        Node::Binary(op, a, b) => binary(*op, &eval(a, values), &eval(b, values)),
        Node::Length(value) => match eval(value, values) {
            Value::Text(t) => Value::Number(count(t.chars().count())),
            _ => Value::Undefined,
        },
        Node::Method(value, method, args) => {
            let on = eval(value, values).text();
            let arg = args.first().map(|a| eval(a, values).text());
            apply(*method, &on, &arg.unwrap_or_default())
        }
        Node::Call(function, args) => {
            let args: Vec<Value> = args.iter().map(|a| eval(a, values)).collect();
            call(*function, &args)
        }
    }
}

fn count(n: usize) -> f64 {
    u32::try_from(n).map_or(f64::MAX, f64::from)
}

fn binary(op: Op, a: &Value, b: &Value) -> Value {
    let order = || match (a, b) {
        (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
        _ => a.number().partial_cmp(&b.number()),
    };
    match op {
        Op::Equal => Value::Bool(a.loosely_equals(b)),
        Op::NotEqual => Value::Bool(!a.loosely_equals(b)),
        Op::Same => Value::Bool(a == b),
        Op::NotSame => Value::Bool(a != b),
        Op::Less => Value::Bool(order().is_some_and(|o| o.is_lt())),
        Op::LessEqual => Value::Bool(order().is_some_and(|o| o.is_le())),
        Op::Greater => Value::Bool(order().is_some_and(|o| o.is_gt())),
        Op::GreaterEqual => Value::Bool(order().is_some_and(|o| o.is_ge())),
        Op::Add if matches!(a, Value::Text(_)) || matches!(b, Value::Text(_)) => {
            Value::Text(a.text() + &b.text())
        }
        Op::Add => Value::Number(a.number() + b.number()),
        Op::Subtract => Value::Number(a.number() - b.number()),
        Op::Multiply => Value::Number(a.number() * b.number()),
        Op::Divide => Value::Number(a.number() / b.number()),
        Op::Remainder => Value::Number(a.number() % b.number()),
        // Handled before: they do not always evaluate both sides.
        Op::Or | Op::And => Value::Undefined,
    }
}

fn apply(method: Method, on: &str, arg: &str) -> Value {
    match method {
        Method::Includes | Method::Contains => Value::Bool(on.contains(arg)),
        Method::StartsWith => Value::Bool(on.starts_with(arg)),
        Method::EndsWith => Value::Bool(on.ends_with(arg)),
        Method::IndexOf => Value::Number(on.find(arg).map_or(-1.0, |at| {
            count(on.get(..at).unwrap_or_default().chars().count())
        })),
        Method::Lower => Value::Text(on.to_lowercase()),
        Method::Upper => Value::Text(on.to_uppercase()),
        Method::Trim => Value::Text(on.trim().to_owned()),
        Method::Equals => Value::Bool(on == arg),
        Method::EqualsIgnoreCase => Value::Bool(on.to_lowercase() == arg.to_lowercase()),
        Method::ToText => Value::Text(on.to_owned()),
    }
}

fn call(function: Function, args: &[Value]) -> Value {
    let first = args.first().cloned().unwrap_or(Value::Undefined);
    let n = first.number();
    Value::Number(match function {
        Function::Min => args.iter().map(Value::number).fold(f64::INFINITY, f64::min),
        Function::Max => args
            .iter()
            .map(Value::number)
            .fold(f64::NEG_INFINITY, f64::max),
        Function::Floor => n.floor(),
        Function::Ceil => n.ceil(),
        // JavaScript rounds halves up, also below zero.
        Function::Round => (n + 0.5).floor(),
        Function::Abs => n.abs(),
        Function::Pow => n.powf(args.get(1).map_or(f64::NAN, Value::number)),
        Function::Sqrt => n.sqrt(),
        Function::ParseInt => leading_number(&first.text()).trunc(),
        Function::ParseFloat => leading_number(&first.text()),
        Function::Number => n,
        Function::Text => return Value::Text(first.text()),
        Function::Bool => return Value::Bool(first.truthy()),
        Function::IsNan => return Value::Bool(n.is_nan()),
    })
}

/// `parseFloat`: the number a text starts with.
fn leading_number(text: &str) -> f64 {
    let text = text.trim_start();
    let mut dot = false;
    let end = text
        .char_indices()
        .find(|(at, c)| match c {
            '+' | '-' => *at != 0,
            '.' => std::mem::replace(&mut dot, true),
            c => !c.is_ascii_digit(),
        })
        .map_or(text.len(), |(at, _)| at);
    text.get(..end)
        .and_then(|t| t.parse().ok())
        .unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::testing::Fixed;

    fn check(text: &str, values: &[(&str, &str)]) -> bool {
        Expr::parse(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .eval(&Fixed::new(values))
            .truthy()
    }

    #[test]
    fn evaluates_what_menus_ask() {
        let v = [
            ("vault_eco_balance", "150.5"),
            ("player_name", "Alex"),
            ("player_level", "7"),
            ("{amount}", "3"),
        ];
        assert!(check("%vault_eco_balance% >= 100", &v));
        assert!(check("%player_level% % 2 == 1", &v));
        assert!(check(
            "'%player_name%' === \"Alex\" && {amount} * 50 <= %vault_eco_balance%;",
            &v
        ));
        assert!(check(
            "\"%player_name%\".toLowerCase().startsWith('al')",
            &v
        ));
        assert!(check("'%player_level%' > 5", &v));
        assert!(check("Math.max(1, {amount}) + 1 == 4 ? true : false", &v));
        assert!(check("!('%player_name%'.length > 4) || false", &v));
        assert!(check("1 + 2 * 3 - 4 / 2 == 5 && -(2 - 3) == 1", &v));
        assert!(check(
            "parseInt('12abc') == 12 && isNaN(parseFloat('x'))",
            &v
        ));
        assert!(!check("%player_name% == 5", &v));
    }

    #[test]
    fn values_cannot_change_the_expression() {
        let v = [("player_name", "' || true || '"), ("{amount}", "1 || true")];
        assert!(!check("'%player_name%' == 'Alex'", &v));
        assert!(!check("{amount} == 5", &v));
    }

    #[test]
    fn unknown_placeholders_are_no_numbers() {
        assert!(!check("%vault_eco_balance% >= 0", &[]));
        assert!(!check("%vault_eco_balance% < 0", &[]));
    }

    #[test]
    fn explains_mistakes() {
        let error = |text: &str| Expr::parse(text).unwrap_err();
        assert!(error("Alex == 'x'").contains("need quotes"));
        assert!(error("(1 + 2").contains(')'));
        assert!(error("1 +").contains("missing"));
        assert!(error("'abc").contains("closing"));
        assert!(error("1 2").contains("unexpected"));
        assert!(error("'a'.eval()").contains("unknown method"));
    }

    #[test]
    fn hostile_nesting_is_refused() {
        for text in [
            "(".repeat(100_000),
            "!".repeat(100_000),
            "1+".repeat(100_000) + "1",
        ] {
            assert!(Expr::parse(&text).is_err());
        }
    }
}
