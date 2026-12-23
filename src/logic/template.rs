//! Texts with placeholders, split into parts once and filled in for every viewer.
//!
//! A placeholder (`%namespace_params%`) and a menu argument (`{name}`) are parts of their own.
//! Their values are inserted, never parsed again, so what a player typed or is called cannot
//! bring placeholders, tags or quotes of its own into a text: the callers of
//! [`Template::render_with`] escape each value for the place it goes to.

/// Where the values of a text come from.
pub trait Values {
    /// The value of `%<namespace>_<params>%`, `None` when nobody knows it.
    fn placeholder(&self, namespace: &str, params: &str) -> Option<String>;
    /// The value of the menu argument `{name}`, `None` when the menu has none of that name.
    fn arg(&self, name: &str) -> Option<String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    /// What stands between the percent signs.
    Placeholder(String),
    /// What stands between the braces.
    Arg(String),
}

/// A text with its placeholders and arguments found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Template {
    parts: Vec<Part>,
}

impl Template {
    pub fn parse(text: &str) -> Template {
        let mut parts = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['%', '{']) {
            let (before, from) = rest.split_at(at);
            plain.push_str(before);
            let percent = from.starts_with('%');
            let after = from.get(1..).unwrap_or_default();
            let inner = if percent {
                placeholder_at(after)
            } else {
                argument_at(after)
            };
            let Some(inner) = inner else {
                plain.push(if percent { '%' } else { '{' });
                rest = after;
                continue;
            };
            if !plain.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut plain)));
            }
            parts.push(if percent {
                Part::Placeholder(inner.to_owned())
            } else {
                Part::Arg(inner.to_owned())
            });
            rest = after.get(inner.len() + 1..).unwrap_or_default();
        }
        plain.push_str(rest);
        if !plain.is_empty() {
            parts.push(Part::Text(plain));
        }
        Template { parts }
    }

    /// The text when it is the same for everybody.
    pub fn as_static(&self) -> Option<&str> {
        match self.parts.as_slice() {
            [] => Some(""),
            [Part::Text(text)] => Some(text),
            _ => None,
        }
    }

    /// The text with the values as they are.
    pub fn render(&self, values: &dyn Values) -> String {
        self.render_with(values, |_, value| value)
    }

    /// The text with every value passed through `escape`, which also gets the text before it.
    /// A placeholder nobody knows stays as it was written.
    pub fn render_with(
        &self,
        values: &dyn Values,
        mut escape: impl FnMut(&str, String) -> String,
    ) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Placeholder(inner) => match resolve(inner, values) {
                    Ok(value) => {
                        let value = escape(&out, value);
                        out.push_str(&value);
                    }
                    Err(inner) => {
                        out.push('%');
                        out.push_str(&inner);
                        out.push('%');
                    }
                },
                Part::Arg(name) => match values.arg(name) {
                    Some(value) => {
                        let value = escape(&out, value);
                        out.push_str(&value);
                    }
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                },
            }
        }
        out
    }

    /// Changes the fixed text around the placeholders.
    #[must_use]
    pub fn map_text(mut self, mut f: impl FnMut(&str) -> String) -> Template {
        for part in &mut self.parts {
            if let Part::Text(text) = part {
                *text = f(text);
            }
        }
        self
    }

    /// The text for a command line: control characters (line breaks above all) are dropped
    /// from the values, so that one line stays one command.
    pub fn render_line(&self, values: &dyn Values) -> String {
        self.render_with(values, |_, value| {
            value.chars().filter(|c| !c.is_control()).collect()
        })
    }

    /// The text for SNBT: in quotes the values are escaped, elsewhere only what numbers and
    /// ids are made of stays. A placeholder that is the whole data is taken as it is.
    pub fn render_snbt(&self, values: &dyn Values) -> String {
        let whole = matches!(
            self.parts.as_slice(),
            [Part::Placeholder(_)] | [Part::Text(_), Part::Placeholder(_)]
        ) && self.parts.first().is_some_and(|p| match p {
            Part::Text(text) => text.trim_end().ends_with("snbt-"),
            _ => true,
        });
        if whole {
            return self.render(values);
        }
        self.render_with(values, |before, value| match open_quote(before) {
            Some(quote) => {
                json_escape(&value).replace('\'', if quote == '\'' { "\\'" } else { "'" })
            }
            None => value
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "_.:+-".contains(*c))
                .collect(),
        })
    }

    /// Whether the fixed text at the start begins with `prefix`, whatever its case.
    pub fn starts_with(&self, prefix: &str) -> bool {
        matches!(self.parts.first(), Some(Part::Text(text))
            if text.trim_start().to_ascii_lowercase().starts_with(prefix))
    }

    /// The text for JSON: the values are escaped for the inside of a JSON string.
    pub fn render_json(&self, values: &dyn Values) -> String {
        self.render_with(values, |_, value| json_escape(&value))
    }
}

/// The quote of the string the end of SNBT is in.
fn open_quote(snbt: &str) -> Option<char> {
    let mut open = None;
    let mut chars = snbt.chars();
    while let Some(c) = chars.next() {
        match (open, c) {
            (Some(_), '\\') => drop(chars.next()),
            (None, '"' | '\'') => open = Some(c),
            (Some(quote), c) if c == quote => open = None,
            _ => {}
        }
    }
    open
}

/// The value of a placeholder, or its inner text (arguments filled in) when nobody knows it.
fn resolve(inner: &str, values: &dyn Values) -> Result<String, String> {
    let inner = fill_arguments(inner, values);
    let (namespace, params) = inner.split_once('_').unwrap_or((&inner, ""));
    values.placeholder(namespace, params).ok_or(inner)
}

/// `%shop_price_{item}%`: arguments inside a placeholder. Their values lose the characters
/// that could end the placeholder or start a nested one. Braces that name no argument stay:
/// they are placeholders inside a placeholder.
fn fill_arguments(inner: &str, values: &dyn Values) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut rest = inner;
    while let Some(at) = rest.find('{') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let after = from.get(1..).unwrap_or_default();
        match argument_at(after).and_then(|name| Some((name, values.arg(name)?))) {
            Some((name, value)) => {
                out.extend(
                    value
                        .chars()
                        .filter(|c| !matches!(c, '%' | '{' | '}') && !c.is_control()),
                );
                rest = after.get(name.len() + 1..).unwrap_or_default();
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The inside of a placeholder that starts here, up to its closing percent sign.
pub fn placeholder_at(after: &str) -> Option<&str> {
    let inner = after.get(..after.find('%')?)?;
    let namespace = inner.split('_').next()?;
    let named = !namespace.is_empty()
        && namespace
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'{' | b'}'));
    (named && !inner.contains('\n')).then_some(inner)
}

/// The name of an argument that starts here, up to its closing brace.
pub fn argument_at(after: &str) -> Option<&str> {
    let name = after.get(..after.find('}')?)?;
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    valid.then_some(name)
}

fn json_escape(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
pub mod testing {
    use super::Values;
    use std::collections::HashMap;

    /// Values for tests: `("player_name", "Alex")` and `("{item}", "stone")`.
    #[derive(Default)]
    pub struct Fixed(HashMap<String, String>);

    impl Fixed {
        pub fn new(values: &[(&str, &str)]) -> Fixed {
            Fixed(
                values
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
            )
        }
    }

    impl Values for Fixed {
        fn placeholder(&self, namespace: &str, params: &str) -> Option<String> {
            self.0.get(&format!("{namespace}_{params}")).cloned()
        }
        fn arg(&self, name: &str) -> Option<String> {
            self.0.get(&format!("{{{name}}}")).cloned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::Fixed;
    use super::*;

    fn render(text: &str, values: &[(&str, &str)]) -> String {
        Template::parse(text).render(&Fixed::new(values))
    }

    #[test]
    fn fills_placeholders_and_arguments() {
        let values = [("player_name", "Alex"), ("{item}", "stone")];
        assert_eq!(
            render("%player_name% buys {item}!", &values),
            "Alex buys stone!"
        );
    }

    #[test]
    fn unknown_ones_and_lone_signs_stay() {
        let values = [("player_name", "Alex")];
        assert_eq!(
            render("100% sure, %player_name%", &values),
            "100% sure, Alex"
        );
        assert_eq!(
            render("%other_x% {nope} {} 5%", &values),
            "%other_x% {nope} {} 5%"
        );
    }

    #[test]
    fn arguments_work_inside_placeholders() {
        let values = [("shop_price_stone", "5"), ("{item}", "%st{one}")];
        assert_eq!(render("%shop_price_{item}%", &values), "5");
        // Braces that are no argument belong to the placeholder.
        assert_eq!(
            render("%math_{player_x}+1%", &[("math_{player_x}+1", "3")]),
            "3"
        );
    }

    #[test]
    fn values_are_never_parsed_again() {
        let values = [("{text}", "%player_name% {text}"), ("player_name", "Alex")];
        assert_eq!(render("{text}", &values), "%player_name% {text}");
    }

    #[test]
    fn values_are_escaped_for_their_place() {
        let values = Fixed::new(&[("{text}", "a\"b\nc")]);
        let t = Template::parse(r#"{"text":"{text}"}"#);
        assert_eq!(t.render_json(&values), r#"{"text":"a\"b\nc"}"#);
        assert_eq!(
            Template::parse("say {text}").render_line(&values),
            "say a\"bc"
        );
    }

    #[test]
    fn knows_static_texts() {
        assert_eq!(Template::parse("50% off").as_static(), Some("50% off"));
        assert_eq!(Template::parse("").as_static(), Some(""));
        assert_eq!(Template::parse("%a_b%").as_static(), None);
    }
}
