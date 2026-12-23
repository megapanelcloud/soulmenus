//! Tags, and what a value of a placeholder may bring into a MiniMessage text.

use super::codes::codes_to_tags;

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
pub(crate) fn tag_at(from: &str) -> Option<&str> {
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

pub(crate) fn has_tag(text: &str) -> bool {
    text.match_indices('<').any(|(at, _)| {
        text.get(at..).and_then(tag_at).is_some_and(|tag| {
            let name = tag_name(tag);
            formats(tag) || OTHER_TAGS.contains(&name.as_str())
        })
    })
}

/// A value for the inside of a MiniMessage text: its formatting stays (tags and legacy codes),
/// everything else is text.
pub(crate) fn safe_value(value: &str) -> String {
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
pub(crate) enum Place {
    Text,
    /// Inside a tag, outside quotes. `start` is where it opens, `args` whether it already
    /// has a `:`, so that what follows is no longer its name.
    Tag {
        start: usize,
        args: bool,
    },
    /// Inside the quotes of a tag.
    Quote(char),
}

/// Where in a MiniMessage text the end of `markup` is. A `<` at the very end counts as the
/// start of a tag: what is put behind it becomes its name.
pub(crate) fn place(markup: &str) -> Place {
    let mut place = Place::Text;
    // Of the tag the quotes belong to.
    let (mut start, mut args) = (0, false);
    let mut chars = markup.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        place = match (place, c) {
            (_, '\\') => {
                chars.next();
                place
            }
            (Place::Text, '<')
                if chars
                    .peek()
                    .is_none_or(|(_, n)| n.is_ascii_alphanumeric() || "/!?#".contains(*n)) =>
            {
                (start, args) = (at, false);
                Place::Tag { start, args }
            }
            (Place::Tag { .. }, '>') => Place::Text,
            (Place::Tag { .. }, '"' | '\'') => Place::Quote(c),
            (Place::Tag { .. }, ':') => {
                args = true;
                Place::Tag { start, args }
            }
            (Place::Quote(quote), c) if c == quote => Place::Tag { start, args },
            _ => place,
        };
    }
    place
}
