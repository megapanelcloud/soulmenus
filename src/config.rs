//! The plugin's `config.toml`.

use soulshale_plugin::Text;

use crate::logic::markup::{Mode, escape};
use crate::logic::menu::Click;

pub const DEFAULTS: &str = include_str!("../config.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub debug: bool,
    pub text: Mode,
    pub upright: bool,
    pub click_cooldown: u64,
    pub shift_cooldown: u64,
    /// The longest cooldown in milliseconds.
    pub max_cooldown: Option<u64>,
    pub aliases: Vec<String>,
    pub page_size: usize,
    pub give_command: String,
    pub take_command: String,
    pub old_placeholders: bool,
}

/// Reads one key of the loaded config: strings as they are, other values as text.
pub trait Source {
    fn string(&self, key: &str) -> Option<String>;
    fn int(&self, key: &str) -> Option<i64>;
    fn bool(&self, key: &str) -> Option<bool>;
}

impl Source for soulshale_plugin::Config {
    fn string(&self, key: &str) -> Option<String> {
        soulshale_plugin::Config::string(self, key).ok()
    }
    fn int(&self, key: &str) -> Option<i64> {
        soulshale_plugin::Config::int(self, key).ok()
    }
    fn bool(&self, key: &str) -> Option<bool> {
        soulshale_plugin::Config::bool(self, key).ok()
    }
}

impl Settings {
    /// How long clicks are ignored after this one.
    pub fn wait_after(&self, click: Click) -> u64 {
        match click {
            Click::ShiftLeft | Click::ShiftRight => self.shift_cooldown,
            _ => self.click_cooldown,
        }
    }

    /// The settings of a config; keys that are missing or of another type take their default,
    /// so an old config works with a new version.
    pub fn read(config: &impl Source, problems: &mut Vec<String>) -> Settings {
        let text = config.string("text.format").unwrap_or_default();
        let mode = Mode::parse(&text).unwrap_or_else(|| {
            if !text.is_empty() {
                problems.push(format!(
                    "text.format: `{text}` is unknown; use auto, legacy or minimessage"
                ));
            }
            Mode::Auto
        });
        let millis = |key: &str, default: u64| {
            config
                .int(key)
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(default)
        };
        Settings {
            debug: config.bool("general.debug").unwrap_or(false),
            text: mode,
            upright: config.bool("text.suppress_default_italics").unwrap_or(true),
            click_cooldown: millis("clicks.cooldown_ms", 75),
            shift_cooldown: millis("clicks.shift_cooldown_ms", 200),
            max_cooldown: config
                .int("cooldowns.max_seconds")
                .and_then(|n| u64::try_from(n).ok())
                .filter(|n| *n > 0)
                .map(|n| n.saturating_mul(1000)),
            aliases: config
                .string("commands.aliases")
                .unwrap_or_default()
                .split(',')
                .map(|name| name.trim().trim_start_matches('/').to_ascii_lowercase())
                .filter(|name| {
                    let valid = name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
                    if !valid {
                        problems.push(format!("commands.aliases: `{name}` is no command name"));
                    }
                    valid && !name.is_empty() && name != "soulmenus"
                })
                .collect(),
            page_size: config
                .int("commands.list_page_size")
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n > 0)
                .unwrap_or(10),
            give_command: config
                .string("permissions.give_command")
                .unwrap_or_default(),
            take_command: config
                .string("permissions.take_command")
                .unwrap_or_default(),
            old_placeholders: config
                .bool("placeholders.deluxemenus_names")
                .unwrap_or(true),
        }
    }
}

/// A message of the config with its `<name>` values, which show as plain text; `None` when it
/// is turned off.
pub fn message(config: &impl Source, key: &str, values: &[(&str, &str)]) -> Option<Text> {
    let mut text = config.string(&format!("messages.{key}"))?;
    for (name, value) in values {
        text = text.replace(&format!("<{name}>"), &escape(value));
    }
    (!text.is_empty()).then(|| Text::mini(&text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Map(HashMap<&'static str, &'static str>);

    impl Source for Map {
        fn string(&self, key: &str) -> Option<String> {
            self.0.get(key).map(|v| (*v).to_owned())
        }
        fn int(&self, key: &str) -> Option<i64> {
            self.0.get(key)?.parse().ok()
        }
        fn bool(&self, key: &str) -> Option<bool> {
            self.0.get(key)?.parse().ok()
        }
    }

    #[test]
    fn missing_keys_take_their_default() {
        let mut problems = Vec::new();
        let s = Settings::read(&Map(HashMap::new()), &mut problems);
        assert!(problems.is_empty());
        assert_eq!(
            (s.click_cooldown, s.shift_cooldown, s.page_size),
            (75, 200, 10)
        );
        assert!(s.upright && s.old_placeholders && !s.debug);
        assert_eq!(s.max_cooldown, None);
    }

    #[test]
    fn mistakes_are_reported() {
        let mut problems = Vec::new();
        let map = Map(HashMap::from([
            ("text.format", "html"),
            ("commands.aliases", "/DM, bad name, soulmenus,"),
            ("cooldowns.max_seconds", "60"),
            ("clicks.cooldown_ms", "-5"),
        ]));
        let s = Settings::read(&map, &mut problems);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert_eq!(s.aliases, ["dm"]);
        assert_eq!(s.max_cooldown, Some(60_000));
        assert_eq!(s.click_cooldown, 75);
    }

    #[test]
    fn values_of_messages_are_plain_text() {
        let map = Map(HashMap::from([
            ("messages.a", "<red>No <white><menu></white>"),
            ("messages.off", ""),
        ]));
        let text = message(&map, "a", &[("menu", "<gold>x")]).unwrap();
        assert!(text.as_str().contains("<gold>x"), "{}", text.as_str());
        assert_eq!(message(&map, "off", &[]), None);
    }

    #[test]
    fn shift_clicks_wait_longer() {
        let mut problems = Vec::new();
        let s = Settings::read(&Map(HashMap::new()), &mut problems);
        assert_eq!(s.wait_after(Click::ShiftLeft), s.shift_cooldown);
        assert_eq!(s.wait_after(Click::ShiftRight), s.shift_cooldown);
        assert_eq!(s.wait_after(Click::Left), s.click_cooldown);
    }
}
