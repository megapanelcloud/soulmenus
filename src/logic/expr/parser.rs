//! Turns the text of an expression into its tree.

use super::{Function, MAX_DEPTH, Method, Node, OPERATORS, Op, Value};
use crate::logic::template::{Template, argument_at, placeholder_at};

pub(crate) fn shorten(text: &str) -> String {
    text.chars().take(20).collect()
}

pub(crate) struct Parser<'t> {
    pub(super) rest: &'t str,
}

impl<'t> Parser<'t> {
    pub(super) fn space(&mut self) {
        self.rest = self.rest.trim_start();
    }

    pub(super) fn eat(&mut self, token: &str) -> bool {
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

    pub(super) fn choice(&mut self, depth: usize) -> Result<Node, String> {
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
