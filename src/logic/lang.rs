//! The plugin's own texts, per language, and the messages of the config that replace them.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use yaml_rust2::{Yaml, YamlLoader};

use crate::logic::markup::escape;

/// The shipped languages by their language code; the first is the fallback.
const SHIPPED: [(&str, &str); 2] = [
    ("en", include_str!("../../lang/en_us.json")),
    ("de", include_str!("../../lang/de.json")),
];

/// The messages versions up to 0.1.3 wrote into `config.toml`. A config that still holds one
/// of them has no text of its own there.
const EARLIER: [(&str, &str); 6] = [
    ("no_menu_permission", "<red>You may not open this menu."),
    (
        "players_only",
        "<red>Only players can open menus. Name a player: /soulmenus open <white><menu></white> <white>\\<player></white>",
    ),
    (
        "unknown_menu",
        "<red>There is no menu <white><menu></white>.",
    ),
    (
        "not_opened",
        "<yellow><white><player></white> does not meet the requirements of <white><menu></white>.",
    ),
    (
        "opened",
        "<gray>Opened <white><menu></white> for <white><player></white>.",
    ),
    (
        "exempt",
        "<red>Menus cannot be opened with the placeholders of <white><player></white>.",
    ),
];

type Table = BTreeMap<String, String>;

static TABLES: LazyLock<BTreeMap<&str, Table>> = LazyLock::new(|| {
    SHIPPED
        .iter()
        .map(|(language, json)| (*language, table(json)))
        .collect()
});

/// A flat JSON object, which is YAML too.
fn table(json: &str) -> Table {
    let documents = YamlLoader::load_from_str(json).unwrap_or_default();
    let Some(Yaml::Hash(entries)) = documents.into_iter().next() else {
        return Table::new();
    };
    entries
        .into_iter()
        .filter_map(|(key, value)| Some((key.into_string()?, value.into_string()?)))
        .collect()
}

/// The language of a client's locale: `de` for `de_DE` or `de_at`.
pub fn language(locale: &str) -> String {
    let code = locale.split(['_', '-']).next().unwrap_or_default();
    code.to_ascii_lowercase()
}

/// The text of a key in a language, English where the language has none.
pub fn text(language: &str, key: &str) -> &'static str {
    let find = |language: &str| TABLES.get(language)?.get(key);
    find(language)
        .or_else(|| find("en"))
        .map_or("", String::as_str)
}

/// Fills the `<name>` values of a text, which show as plain text.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("<{name}>"), &escape(value))
    })
}

/// The markup of a message: what the operator wrote in `messages.<key>` (empty turns it
/// off), else the shipped text in the reader's language behind the prefix.
pub fn message(own: Option<&str>, language: &str, key: &str, values: &[(&str, &str)]) -> String {
    let earlier = |own: &str| EARLIER.iter().any(|(k, text)| *k == key && *text == own);
    match own.filter(|own| !earlier(own)) {
        Some(own) => fill(own, values),
        None => {
            let shipped = fill(text(language, key), values);
            format!("{}{shipped}", text(language, "prefix"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_languages_have_the_same_keys() {
        let keys: Vec<Vec<&String>> = TABLES.values().map(|t| t.keys().collect()).collect();
        assert!(keys[0].len() > 40);
        assert_eq!(keys[0], keys[1]);
    }

    #[test]
    fn languages_fall_back_to_english() {
        assert_eq!(language("de_AT"), "de");
        assert_eq!(text("fr", "list.next"), "Next »");
        assert_eq!(text("de", "list.next"), "Weiter »");
    }

    #[test]
    fn texts_of_the_operator_win_and_old_defaults_do_not() {
        let own = |own| message(own, "de", "no_menu_permission", &[]);
        assert_eq!(own(Some("<red>Nope")), "<red>Nope");
        assert_eq!(own(Some("")), "");
        assert!(own(Some("<red>You may not open this menu.")).contains("Du darfst"));
        assert!(own(None).starts_with("<gold>"));
    }

    #[test]
    fn values_are_plain_text() {
        let filled = fill("<white><menu></white>", &[("menu", "<gold>x")]);
        assert_eq!(filled, format!("<white>{}</white>", escape("<gold>x")));
    }
}
