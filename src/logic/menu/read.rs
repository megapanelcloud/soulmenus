//! Reads the keys of a menu.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::items::read_items;
use super::kind::TYPES;
use super::localize::{languages, localize};
use super::{Arg, Kind, MAX_SIZE, Menu};
use crate::logic::actions::{self, Actions};
use crate::logic::markup::{Markup, Mode};
use crate::logic::requirement::Requirements;
use crate::logic::yaml::{self, Node, Problems};

/// Shortest time between two refreshes, in ticks.
const MIN_INTERVAL: u64 = 1;

const KEYS: &[&str] = &[
    "menu_title",
    "inventory_type",
    "size",
    "open_command",
    "register_command",
    "args",
    "args_usage_message",
    "open_permission",
    "open_requirement",
    "open_commands",
    "close_commands",
    "refresh",
    "refresh_interval",
    "update_interval",
    "items",
    "enable_open_requirements_bypass_permissions",
    "arguments_support_placeholders",
    "parse_placeholders_after_arguments",
];

impl Menu {
    /// Reads a menu file. The menu is `None` when nothing can be made of it; mistakes in it
    /// are listed either way.
    pub fn read(name: &str, text: &str, mode: Mode) -> (Option<Menu>, Vec<String>) {
        let file = match yaml::parse(text) {
            Ok(file) => file,
            Err(e) => return (None, vec![e]),
        };
        let read = |language: Option<&str>| {
            let file = localize(&file, language);
            let problems = Problems::default();
            let menu = Menu::read_root(name, &Node::root(&file, &problems), mode);
            (menu, problems.into_list())
        };
        let (mut menu, mut problems) = read(None);
        if let Some(menu) = &mut menu {
            for language in languages(&file) {
                let (variant, found) = read(Some(&language));
                // Only what the twins add; the rest is listed already.
                let new: Vec<String> = found
                    .into_iter()
                    .filter(|p| !problems.contains(p))
                    .map(|p| format!("in `{language}`: {p}"))
                    .collect();
                problems.extend(new);
                if let Some(variant) = variant {
                    menu.variants.insert(language, Arc::new(variant));
                }
            }
        }
        (menu, problems)
    }

    /// A menu without items or commands.
    pub fn empty(name: &str, title: Markup) -> Menu {
        Menu {
            name: name.to_owned(),
            title,
            kind: Kind {
                id: "minecraft:generic_9x1",
                size: 9,
                gives_back: false,
            },
            commands: Vec::new(),
            register: false,
            args: Vec::new(),
            usage: None,
            permission: None,
            requirement: None,
            bypass: false,
            open: Actions::new(),
            close: Actions::new(),
            refresh: None,
            update: None,
            items: Vec::new(),
            slots: Vec::new(),
            variants: BTreeMap::new(),
        }
    }

    fn read_root(name: &str, root: &Node<'_>, mode: Mode) -> Option<Menu> {
        root.only(KEYS);
        for key in [
            "arguments_support_placeholders",
            "parse_placeholders_after_arguments",
        ] {
            if root.bool_of(key, false) {
                root.problem(format_args!(
                    "`{key}` is not supported: what a player types never becomes a placeholder"
                ));
            }
        }
        let title = root
            .get("menu_title")
            .and_then(|n| n.texts().into_iter().next())
            .unwrap_or_else(|| name.to_owned());
        let kind = read_kind(root)?;
        let interval = |key: &str| {
            let seconds = root
                .get(key)
                .and_then(|n| n.number::<f64>())
                .unwrap_or(10.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let ticks = (seconds * 20.0).round() as u64;
            ticks.max(MIN_INTERVAL)
        };
        let (items, slots) = read_items(root, &kind, mode);
        let requirement = |key: &str| root.get(key).map(|n| Requirements::read(&n, mode));
        let menu = Menu {
            name: name.to_owned(),
            title: Markup::parse(&title, mode),
            kind,
            commands: read_commands(root),
            register: root.bool_of("register_command", true),
            args: read_args(root, mode),
            usage: root
                .get("args_usage_message")
                .map(|n| Markup::parse(&n.texts().join("\n"), mode)),
            permission: read_permission(root, name),
            requirement: requirement("open_requirement"),
            bypass: root.bool_of("enable_open_requirements_bypass_permissions", false),
            open: actions::read(root, "open_commands", mode),
            close: actions::read(root, "close_commands", mode),
            refresh: root
                .bool_of("refresh", false)
                .then(|| interval("refresh_interval")),
            update: items
                .iter()
                .any(|i| i.update)
                .then(|| interval("update_interval")),
            items,
            slots,
            variants: BTreeMap::new(),
        };
        if menu.items.is_empty() {
            root.problem("the menu has no items");
        }
        Some(menu)
    }
}

fn read_kind(root: &Node<'_>) -> Option<Kind> {
    let name = root
        .text_of("inventory_type")
        .map_or_else(|| "CHEST".to_owned(), |t| t.trim().to_ascii_uppercase());
    let size = match root.get("size") {
        Some(node) => match node.number::<usize>() {
            Some(size @ 1..=MAX_SIZE) => {
                if size % 9 != 0 && name == "CHEST" {
                    node.problem(format_args!(
                        "{size} is no multiple of 9; the menu gets {} slots",
                        size.div_ceil(9) * 9
                    ));
                }
                size
            }
            Some(_) => {
                node.problem("the size must be 9 to 54; 54 is used");
                MAX_SIZE
            }
            None => MAX_SIZE,
        },
        None => MAX_SIZE,
    };
    let kind = Kind::of(&name, size);
    if kind.is_none() {
        root.problem(format_args!(
            "the menu is not loaded: `inventory_type` {name} is unknown; use one of {TYPES}"
        ));
    }
    kind
}

fn read_commands(root: &Node<'_>) -> Vec<String> {
    let Some(node) = root.get("open_command") else {
        return Vec::new();
    };
    let mut commands = Vec::new();
    for text in node.texts() {
        let command = text.trim().trim_start_matches('/').to_lowercase();
        if command.is_empty() || command.contains(char::is_whitespace) {
            node.problem(format_args!("`{text}` is no command name"));
        } else if !commands.contains(&command) {
            commands.push(command);
        }
    }
    commands
}

/// Arguments are a list of names or a section with a `requirements` list for each.
fn read_args(root: &Node<'_>, mode: Mode) -> Vec<Arg> {
    let Some(node) = root.get("args") else {
        return Vec::new();
    };
    let mut args = Vec::new();
    let mut add = |name: &str, requirement| {
        let name = name.trim();
        if crate::logic::template::argument_at(&format!("{name}}}")).is_none() {
            node.problem(format_args!(
                "`{name}` is no argument name; use letters, digits, `_`, `-` and `.`"
            ));
        }
        args.push(Arg {
            name: name.to_owned(),
            requirement,
        });
    };
    if node.is_section() {
        for (name, entry) in node.entries() {
            // Anything written below an argument was meant to check it: a misspelt
            // `requirements` is never met.
            let requirement = (!entry.is_blank()).then(|| Requirements::read(&entry, mode));
            add(&name, requirement);
        }
    } else {
        for name in node.texts() {
            add(&name, None);
        }
    }
    args
}

/// `open_permission`: `true` for `soulmenus.menu.<name>`, or a node of its own.
fn read_permission(root: &Node<'_>, name: &str) -> Option<String> {
    let node = root.get("open_permission")?;
    let own = || Some(format!("soulmenus.menu.{name}"));
    let Some(text) = node.text() else {
        // Something was meant to protect the menu.
        node.problem(format_args!("soulmenus.menu.{name} is used"));
        return own();
    };
    match text.trim() {
        "false" => None,
        "true" => Some(format!("soulmenus.menu.{name}")),
        text => {
            let valid = !text.is_empty()
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b));
            if !valid {
                node.problem(format_args!(
                    "`{text}` is no permission; soulmenus.menu.{name} is used"
                ));
                return Some(format!("soulmenus.menu.{name}"));
            }
            Some(text.to_owned())
        }
    }
}
