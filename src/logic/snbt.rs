//! A small reader of SNBT (and JSON, which is close enough), for the few item components the
//! plugin looks into: names, lore and model data.

/// Deepest nesting read; deeper data is not what an item name looks like.
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Snbt {
    Text(String),
    /// A number or a word without quotes, as written.
    Bare(String),
    List(Vec<Snbt>),
    Compound(Vec<(String, Snbt)>),
}

impl Snbt {
    pub fn parse(text: &str) -> Option<Snbt> {
        let mut reader = Reader {
            chars: text.chars().collect(),
            at: 0,
        };
        let value = reader.value(0)?;
        reader.space();
        (reader.at == reader.chars.len()).then_some(value)
    }

    pub fn get(&self, key: &str) -> Option<&Snbt> {
        match self {
            Snbt::Compound(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn list(&self) -> &[Snbt] {
        match self {
            Snbt::List(items) => items,
            _ => &[],
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Snbt::Text(text) | Snbt::Bare(text) => Some(text),
            _ => None,
        }
    }

    /// A number, whatever its type suffix; `true` and `false` are 1 and 0.
    pub fn number(&self) -> Option<f64> {
        let text = self.text()?;
        match text {
            "true" => return Some(1.0),
            "false" => return Some(0.0),
            _ => {}
        }
        text.parse().ok().or_else(|| {
            text.strip_suffix(['b', 'B', 's', 'S', 'l', 'L', 'f', 'F', 'd', 'D'])?
                .parse()
                .ok()
        })
    }

    /// The words of a text component without its formatting.
    pub fn words(&self) -> String {
        match self {
            Snbt::Text(text) | Snbt::Bare(text) => text.clone(),
            Snbt::List(items) => items.iter().map(Snbt::words).collect(),
            Snbt::Compound(_) => {
                let own = self.get("text").and_then(Snbt::text).unwrap_or_default();
                let more = self.get("extra").map(Snbt::words).unwrap_or_default();
                format!("{own}{more}")
            }
        }
    }
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += 1;
        Some(c)
    }

    fn space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.space();
        let found = self.peek() == Some(c);
        if found {
            self.at += 1;
        }
        found
    }

    fn value(&mut self, depth: usize) -> Option<Snbt> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.space();
        match self.peek()? {
            '{' => self.compound(depth),
            '[' => self.list(depth),
            '"' | '\'' => self.quoted().map(Snbt::Text),
            _ => self.bare().map(Snbt::Bare),
        }
    }

    fn compound(&mut self, depth: usize) -> Option<Snbt> {
        self.eat('{');
        let mut entries = Vec::new();
        while !self.eat('}') {
            self.space();
            let key = match self.peek()? {
                '"' | '\'' => self.quoted()?,
                _ => self.bare()?,
            };
            if !self.eat(':') {
                return None;
            }
            entries.push((key, self.value(depth + 1)?));
            if !self.eat(',') && self.peek() != Some('}') {
                return None;
            }
        }
        Some(Snbt::Compound(entries))
    }

    fn list(&mut self, depth: usize) -> Option<Snbt> {
        self.eat('[');
        self.space();
        // `[I; 1, 2]`: the type of an array does not matter here.
        if matches!(self.peek(), Some('B' | 'I' | 'L')) && self.chars.get(self.at + 1) == Some(&';')
        {
            self.at += 2;
        }
        let mut items = Vec::new();
        while !self.eat(']') {
            items.push(self.value(depth + 1)?);
            if !self.eat(',') && self.peek() != Some(']') {
                return None;
            }
        }
        Some(Snbt::List(items))
    }

    fn quoted(&mut self) -> Option<String> {
        let quote = self.next()?;
        let mut out = String::new();
        loop {
            match self.next()? {
                c if c == quote => return Some(out),
                '\\' => match self.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    's' => out.push(' '),
                    'x' => out.push(self.code(2)?),
                    'u' => out.push(self.code(4)?),
                    c => out.push(c),
                },
                c => out.push(c),
            }
        }
    }

    /// The character of an escape with `digits` hex digits; half of a surrogate pair reads as
    /// the replacement character.
    fn code(&mut self, digits: usize) -> Option<char> {
        let hex: String = (0..digits).filter_map(|_| self.next()).collect();
        let code = u32::from_str_radix(&hex, 16).ok()?;
        Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn bare(&mut self) -> Option<String> {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
        {
            self.at += 1;
        }
        let word: String = self.chars.get(start..self.at)?.iter().collect();
        (!word.is_empty()).then_some(word)
    }
}

/// A quoted SNBT string.
pub fn quote(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\x{:02x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_words_of_a_component() {
        let words = |text: &str| Snbt::parse(text).map(|v| v.words());
        assert_eq!(words(r#""Plain""#).as_deref(), Some("Plain"));
        assert_eq!(
            words(
                r#"{text:"",italic:false,extra:[{"text":"Gold ",color:"gold",extra:[{text:"\"bar\""}]},"!"]}"#
            )
            .as_deref(),
            Some("Gold \"bar\"!")
        );
    }

    #[test]
    fn reads_model_data() {
        let v = Snbt::parse("{floats:[5.0f, 2], flags:[1b, false], colors:[I; 1, -2]}").unwrap();
        let floats: Vec<_> = v
            .get("floats")
            .unwrap()
            .list()
            .iter()
            .map(Snbt::number)
            .collect();
        assert_eq!(floats, [Some(5.0), Some(2.0)]);
        assert_eq!(v.get("flags").unwrap().list()[0].number(), Some(1.0));
        assert_eq!(v.get("colors").unwrap().list()[1].number(), Some(-2.0));
    }

    #[test]
    fn refuses_broken_and_hostile_input() {
        for bad in ["", "{", "{a}", "[1", "\"x", "{a:1} x", "[1 2]"] {
            assert_eq!(Snbt::parse(bad), None, "{bad}");
        }
        assert_eq!(Snbt::parse(&"[".repeat(100_000)), None);
    }

    #[test]
    fn quotes_what_it_reads_back() {
        let text = "a \"b\" \\ \n\u{1} ü";
        assert_eq!(Snbt::parse(&quote(text)), Some(Snbt::Text(text.to_owned())));
    }
}
