//! Legacy colour codes.

use super::values::{Place, place, tag_at};

/// `§a` as `&a`: values of other plugins may bring either.
pub(crate) fn section_to_ampersand(text: &str) -> String {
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
pub(crate) fn codes_to_tags(text: &str) -> String {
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
