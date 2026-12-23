//! The value of a parsed expression.

use super::{Function, Method, Node, Op, Value};
use crate::logic::template::Values;

pub(super) fn eval(node: &Node, values: &dyn Values) -> Value {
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
