//! Formatted texts of menu files: legacy codes (`&6Gold`, `&#ff8800`) as DeluxeMenus uses
//! them, or MiniMessage tags (`<gold>`), told apart per text.
//!
//! Values of placeholders may colour a MiniMessage text but not make it clickable: every tag
//! of a value that is not plain formatting is escaped.

mod codes;
#[cfg(test)]
mod tests;
mod values;

use soulshale_plugin::{Component, Text};

use crate::logic::snbt::Snbt;
use crate::logic::template::{Template, Values};
use codes::{codes_to_tags, section_to_ampersand};
use values::{Place, has_tag, place, safe_value};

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
            // The tag whose name a value has written.
            let mut named = None;
            self.template.render_with(values, |before, value| {
                match place(before) {
                    Place::Text => safe_value(&value),
                    // In quotes the text is read as markup of its own, as in a hover.
                    Place::Quote(quote) => safe_value(&value)
                        .replace('\\', "\\\\")
                        .replace(quote, &format!("\\{quote}")),
                    // A value in the name of a tag cannot give that tag arguments:
                    // `<{who}>` stays without them, whatever `who` is.
                    Place::Tag { start, args } => {
                        let name = !args || named == Some(start);
                        if !args {
                            named = Some(start);
                        }
                        value
                            .chars()
                            .filter(|c| !matches!(c, '<' | '>' | '\'' | '"' | '\\'))
                            .filter(|c| !(name && *c == ':'))
                            .collect()
                    }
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

/// Escapes a text for the inside of a quoted argument of a tag, such as `<click:…:'here'>`.
pub fn quote(text: &str) -> String {
    escape(text).replace('\'', "\\'")
}
