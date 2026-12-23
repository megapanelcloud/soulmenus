//! Formatted texts of menu files: legacy codes (`&6Gold`, `&#ff8800`) as DeluxeMenus uses
//! them, or MiniMessage tags (`<gold>`), told apart per text.
//!
//! Values of placeholders may colour a MiniMessage text but not make it clickable: every tag
//! of a value that is not plain formatting is escaped.

use soulshale_plugin::{Component, Text};

use crate::snbt::Snbt;
use crate::template::{Template, Values};

/// How texts of menu files are read (`text.format` of the config).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// MiniMessage for texts with a MiniMessage tag, legacy codes for all others.
    #[default]
    Auto,
    Legacy,
    Mini,
}

impl Mode {
    pub fn parse(name: &str) -> Option<Mode> {
        match name.to_ascii_lowercase().as_str() {
            "auto" => Some(Mode::Auto),
            "legacy" => Some(Mode::Legacy),
            "minimessage" => Some(Mode::Mini),
            _ => None,
        }
    }
}

/// A formatted text with placeholders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Markup {
    template: Template,
    mini: bool,
}

impl Markup {
    pub fn parse(text: &str, mode: Mode) -> Markup {
        let mini = match mode {
            Mode::Auto => has_tag(text),
            Mode::Legacy => false,
            Mode::Mini => true,
        };
        let template = Template::parse(text);
        Markup {
            // Legacy codes work next to tags, too.
            template: if mini {
                template.map_text(codes_to_tags)
            } else {
                template
            },
            mini,
        }
    }

    /// The text for a viewer.
    pub fn text(&self, values: &dyn Values) -> Text {
        self.read(&self.fill(values))
    }

    /// The text for a viewer, one per line: values may bring line breaks of their own.
    pub fn lines(&self, values: &dyn Values) -> Vec<Text> {
        self.fill(values)
            .split('\n')
            .map(|l| self.read(l))
            .collect()
    }

    /// The words for a viewer, without formatting.
    pub fn words(&self, values: &dyn Values) -> String {
        words(&self.text(values))
    }

    fn fill(&self, values: &dyn Values) -> String {
        if self.mini {
            self.template.render_with(values, |before, value| {
                match place(before) {
                    Place::Text => safe_value(&value),
                    // In quotes the text is read as markup of its own, as in a hover.
                    Place::Quote(quote) => safe_value(&value)
                        .replace('\\', "\\\\")
                        .replace(quote, &format!("\\{quote}")),
                    Place::Tag => value
                        .chars()
                        .filter(|c| !matches!(c, '<' | '>' | '\'' | '"' | '\\'))
                        .collect(),
                }
            })
        } else {
            self.template.render(values)
        }
    }

    fn read(&self, filled: &str) -> Text {
        if self.mini {
            Text::mini(filled)
        } else {
            Text::legacy(&section_to_ampersand(filled))
        }
    }
}

/// The words of a text without formatting.
pub fn words(text: &Text) -> String {
    if text.is_json() {
        Snbt::parse(text.as_str()).map_or_else(String::new, |v| v.words())
    } else {
        text.as_str().to_owned()
    }
}

/// The text without the italics the client gives custom names and lore, unless it asks for
/// them itself.
pub fn upright(text: &Text) -> Text {
    let inner = if text.is_json() {
        text.as_str().to_owned()
    } else {
        Component::text(text.as_str()).to_json()
    };
    Text::json(format!(r#"{{"text":"","italic":false,"extra":[{inner}]}}"#))
}

/// Escapes a text so that it reads as itself in MiniMessage.
pub fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('<', "\\<")
}

const FORMAT_TAGS: &[&str] = &[
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "grey",
    "dark_gray",
    "dark_grey",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
    "color",
    "colour",
    "c",
    "bold",
    "b",
    "italic",
    "i",
    "em",
    "underlined",
    "u",
    "strikethrough",
    "st",
    "obfuscated",
    "obf",
    "reset",
    "gradient",
    "rainbow",
    "transition",
    "pride",
    "shadow",
];

const OTHER_TAGS: &[&str] = &[
    "click",
    "hover",
    "key",
    "lang",
    "tr",
    "translate",
    "lang_or",
    "tr_or",
    "translate_or",
    "insert",
    "insertion",
    "font",
    "newline",
    "br",
    "selector",
    "sel",
    "score",
    "nbt",
    "data",
    "sprite",
    "head",
];

/// The tag that starts at a `<`: what stands between the brackets.
fn tag_at(from: &str) -> Option<&str> {
    let inner = from.strip_prefix('<')?;
    inner.get(..inner.find('>')?)
}

fn tag_name(tag: &str) -> String {
    let tag = tag.trim_start_matches(['/', '!']).trim_end_matches('/');
    tag.split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn is_hex(name: &str) -> bool {
    name.strip_prefix('#')
        .is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Whether a tag only formats.
fn formats(tag: &str) -> bool {
    let name = tag_name(tag);
    (is_hex(&name) || FORMAT_TAGS.contains(&name.as_str()))
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:#/!.-".contains(&b))
}

fn has_tag(text: &str) -> bool {
    text.match_indices('<').any(|(at, _)| {
        text.get(at..).and_then(tag_at).is_some_and(|tag| {
            let name = tag_name(tag);
            formats(tag) || OTHER_TAGS.contains(&name.as_str())
        })
    })
}

/// A value for the inside of a MiniMessage text: its formatting stays (tags and legacy codes),
/// everything else is text.
fn safe_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find(['<', '\\']) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        match tag_at(from).filter(|tag| formats(tag)) {
            Some(tag) => {
                out.push('<');
                out.push_str(tag);
                out.push('>');
                rest = from.get(tag.len() + 2..).unwrap_or_default();
            }
            None => {
                out.push_str(if from.starts_with('<') { "\\<" } else { "\\\\" });
                rest = from.get(1..).unwrap_or_default();
            }
        }
    }
    out.push_str(rest);
    codes_to_tags(&out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Text,
    /// Inside a tag, outside quotes.
    Tag,
    /// Inside the quotes of a tag.
    Quote(char),
}

/// Where in a MiniMessage text the end of `markup` is.
fn place(markup: &str) -> Place {
    let mut place = Place::Text;
    let mut chars = markup.chars().peekable();
    while let Some(c) = chars.next() {
        place = match (place, c) {
            (_, '\\') => {
                chars.next();
                place
            }
            (Place::Text, '<')
                if chars
                    .peek()
                    .is_some_and(|n| n.is_ascii_alphanumeric() || "/!?#".contains(*n)) =>
            {
                Place::Tag
            }
            (Place::Tag, '>') => Place::Text,
            (Place::Tag, '"' | '\'') => Place::Quote(c),
            (Place::Quote(quote), c) if c == quote => Place::Tag,
            _ => place,
        };
    }
    place
}

/// `§a` as `&a`: values of other plugins may bring either.
fn section_to_ampersand(text: &str) -> String {
    if !text.contains('§') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let code = chars
            .peek()
            .is_some_and(|n| is_code(*n) || "xX#".contains(*n));
        out.push(if c == '§' && code { '&' } else { c });
    }
    out
}

fn is_code(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), '0'..='9' | 'a'..='f' | 'k'..='o' | 'r')
}

/// Legacy codes as MiniMessage tags, outside of tags only (`&` is also part of web addresses).
/// A colour ends the decorations before it, as it does in legacy text.
fn codes_to_tags(text: &str) -> String {
    if !text.contains(['&', '§']) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut open: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(tag) = tag_at(rest).filter(|_| place(&out) == Place::Text && c == '<') {
            let len = tag.len() + 2;
            out.push_str(rest.get(..len).unwrap_or_default());
            rest = rest.get(len..).unwrap_or_default();
            continue;
        }
        let code = matches!(c, '&' | '§')
            .then(|| code_at(rest.get(c.len_utf8()..).unwrap_or_default()))
            .flatten();
        let Some((code, len)) = code else {
            out.push(c);
            rest = rest.get(c.len_utf8()..).unwrap_or_default();
            continue;
        };
        match code {
            Code::Color(tag) => {
                for tag in open.drain(..).rev() {
                    out.push_str(&format!("</{tag}>"));
                }
                out.push_str(&format!("<{tag}>"));
            }
            Code::Decoration(tag) => {
                open.push(tag);
                out.push_str(&format!("<{tag}>"));
            }
            Code::Reset => {
                open.clear();
                out.push_str("<reset>");
            }
        }
        rest = rest.get(c.len_utf8() + len..).unwrap_or_default();
    }
    out
}

enum Code {
    Color(String),
    Decoration(&'static str),
    Reset,
}

/// The code after an ampersand and its length in bytes.
fn code_at(after: &str) -> Option<(Code, usize)> {
    let first = after.chars().next()?.to_ascii_lowercase();
    if first == '#' {
        let hex = after.get(1..7)?;
        return hex
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
            .then(|| (Code::Color(format!("#{hex}")), 7));
    }
    if first == 'x' {
        // `&x&f&f&8&8&0&0`
        let chars: Vec<char> = after.chars().skip(1).take(12).collect();
        let (signs, digits): (Vec<char>, Vec<char>) = chars
            .as_chunks()
            .0
            .iter()
            .map(|[sign, digit]| (*sign, *digit))
            .unzip();
        let valid = digits.len() == 6
            && signs.iter().all(|c| matches!(c, '&' | '§'))
            && digits.iter().all(char::is_ascii_hexdigit);
        let len = 1 + chars.iter().map(|c| c.len_utf8()).sum::<usize>();
        return valid.then(|| (Code::Color(format!("#{}", String::from_iter(digits))), len));
    }
    let code = match first {
        '0' => Code::Color("black".into()),
        '1' => Code::Color("dark_blue".into()),
        '2' => Code::Color("dark_green".into()),
        '3' => Code::Color("dark_aqua".into()),
        '4' => Code::Color("dark_red".into()),
        '5' => Code::Color("dark_purple".into()),
        '6' => Code::Color("gold".into()),
        '7' => Code::Color("gray".into()),
        '8' => Code::Color("dark_gray".into()),
        '9' => Code::Color("blue".into()),
        'a' => Code::Color("green".into()),
        'b' => Code::Color("aqua".into()),
        'c' => Code::Color("red".into()),
        'd' => Code::Color("light_purple".into()),
        'e' => Code::Color("yellow".into()),
        'f' => Code::Color("white".into()),
        'k' => Code::Decoration("obf"),
        'l' => Code::Decoration("b"),
        'm' => Code::Decoration("st"),
        'n' => Code::Decoration("u"),
        'o' => Code::Decoration("i"),
        'r' => Code::Reset,
        _ => return None,
    };
    Some((code, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::testing::Fixed;

    fn json(text: &str, values: &[(&str, &str)]) -> String {
        Markup::parse(text, Mode::Auto)
            .text(&Fixed::new(values))
            .as_str()
            .to_owned()
    }

    #[test]
    fn tells_the_two_formats_apart() {
        assert_eq!(json("&6Gold", &[]), json("<gold>Gold", &[]));
        assert_eq!(json("&#ff8800x", &[]), json("<#ff8800>x", &[]));
        // Not a tag: stays legacy text.
        assert!(!Markup::parse("&a<3 <you>", Mode::Auto).mini);
        assert!(Markup::parse("<click:open_url:'https://a.b'>x", Mode::Auto).mini);
        assert!(!Markup::parse("<gold>x", Mode::Legacy).mini);
    }

    #[test]
    fn codes_work_next_to_tags() {
        assert_eq!(
            codes_to_tags("&lBold &aGreen&r <gold>x"),
            "<b>Bold </b><green>Green<reset> <gold>x"
        );
        assert_eq!(codes_to_tags("&x&f&f&8&8&0&0x"), "<#ff8800>x");
        let link = "<click:open_url:'https://a.b/?a=1&b=2'>&bx";
        assert_eq!(
            codes_to_tags(link),
            "<click:open_url:'https://a.b/?a=1&b=2'><aqua>x"
        );
        assert_eq!(codes_to_tags("Tom & Jerry &"), "Tom & Jerry &");
    }

    #[test]
    fn values_format_but_do_nothing_else() {
        let name = [("player_name", "<red>A<click:run_command:/op me>B</click>")];
        let shown = json("<gold>%player_name%", &name);
        assert!(shown.contains("\"red\""), "{shown}");
        assert!(!shown.contains("click_event"), "{shown}");
        assert!(shown.contains("<click:run_command:/op me>"), "{shown}");
        // The template's own click stays.
        let own = json("<click:run_command:/spawn>%player_name%</click>", &name);
        assert_eq!(own.matches("click_event").count(), 1, "{own}");
    }

    #[test]
    fn values_cannot_leave_quotes_or_tags() {
        let name = [("player_name", "x'><click:run_command:/op me>")];
        for template in [
            "<hover:show_text:'%player_name%'>hi</hover>",
            "<hover:show_text:%player_name%>hi</hover>",
            "<gold>\\%player_name%",
        ] {
            let shown = json(template, &name);
            assert!(!shown.contains("click_event"), "{template}: {shown}");
        }
    }

    #[test]
    fn legacy_values_with_section_signs_are_read() {
        assert_eq!(
            json("&7%player_name%", &[("player_name", "§cAlex")]),
            json("&7&cAlex", &[])
        );
    }

    #[test]
    fn gives_words_and_lines() {
        let values = Fixed::new(&[("player_name", "A\n&bB")]);
        let m = Markup::parse("&6%player_name%", Mode::Auto);
        assert_eq!(m.lines(&values).len(), 2);
        assert_eq!(m.words(&values), "A\nB");
        assert_eq!(words(&upright(&Text::plain("a \"b\""))), "a \"b\"");
    }
}
