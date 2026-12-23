//! Menus as their files describe them.

use std::collections::BTreeMap;

use crate::actions::{self, Action, Actions};
use crate::item::{self, Look, Material};
use crate::markup::{Markup, Mode};
use crate::requirement::Requirements;
use crate::yaml::{self, Node, Problems};

/// The slots of the biggest chest menu.
const MAX_SIZE: usize = 54;
/// Shortest time between two refreshes, in ticks.
const MIN_INTERVAL: u64 = 1;

#[derive(Clone, Debug)]
pub struct Menu {
    pub name: String,
    pub title: Markup,
    pub kind: Kind,
    /// The commands that open it.
    pub commands: Vec<String>,
    /// Whether the commands become commands of the server. Else the plugin only listens for
    /// them.
    pub register: bool,
    pub args: Vec<Arg>,
    pub usage: Option<Markup>,
    /// The permission a player needs to open it.
    pub permission: Option<String>,
    pub requirement: Option<Requirements>,
    /// Whether a permission lets players skip the requirement.
    pub bypass: bool,
    pub open: Actions,
    pub close: Actions,
    /// Ticks between two refreshes of the whole menu.
    pub refresh: Option<u64>,
    /// Ticks between two updates of the items with `update`.
    pub update: Option<u64>,
    pub items: Vec<Item>,
    /// For each slot the items that may stand there, the first choice first.
    pub slots: Vec<Vec<usize>>,
}

/// The kind of window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// The game's menu type.
    pub id: &'static str,
    pub size: usize,
    /// Whether the server hands the items in it to the player when it closes, as it does with
    /// a crafting table.
    pub gives_back: bool,
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: String,
    pub requirement: Option<Requirements>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub update: bool,
    pub view: Option<Requirements>,
    pub look: Look,
    pub clicks: Clicks,
}

/// What clicks on an item do.
#[derive(Clone, Debug, Default)]
pub struct Clicks {
    pub any: Option<OnClick>,
    pub left: Option<OnClick>,
    pub right: Option<OnClick>,
    pub shift_left: Option<OnClick>,
    pub shift_right: Option<OnClick>,
    pub middle: Option<OnClick>,
}

#[derive(Clone, Debug)]
pub struct OnClick {
    pub requirement: Option<Requirements>,
    pub commands: Actions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    ShiftLeft,
    ShiftRight,
    Middle,
    /// A number key, the off hand key or the drop key.
    Key,
}

impl Clicks {
    /// What a click does. An item with `click_commands` does the same for every click.
    pub fn on(&self, click: Click) -> Option<&OnClick> {
        self.any.as_ref().or(match click {
            Click::Left => self.left.as_ref(),
            Click::Right => self.right.as_ref(),
            Click::ShiftLeft => self.shift_left.as_ref(),
            Click::ShiftRight => self.shift_right.as_ref(),
            Click::Middle => self.middle.as_ref(),
            Click::Key => None,
        })
    }
}

impl Kind {
    /// The kind for an inventory type of Bukkit; `size` counts for chests only.
    fn of(name: &str, size: usize) -> Option<Kind> {
        let (id, size, gives_back) = match name {
            "CHEST" => match size.div_ceil(9) {
                0 | 1 => ("minecraft:generic_9x1", 9, false),
                2 => ("minecraft:generic_9x2", 18, false),
                3 => ("minecraft:generic_9x3", 27, false),
                4 => ("minecraft:generic_9x4", 36, false),
                5 => ("minecraft:generic_9x5", 45, false),
                _ => ("minecraft:generic_9x6", MAX_SIZE, false),
            },
            "DISPENSER" | "DROPPER" => ("minecraft:generic_3x3", 9, false),
            "HOPPER" => ("minecraft:hopper", 5, false),
            "SHULKER_BOX" => ("minecraft:shulker_box", 27, false),
            "FURNACE" => ("minecraft:furnace", 3, false),
            "SMOKER" => ("minecraft:smoker", 3, false),
            "BLAST_FURNACE" => ("minecraft:blast_furnace", 3, false),
            "BREWING" => ("minecraft:brewing_stand", 5, false),
            "BEACON" => ("minecraft:beacon", 1, true),
            "ANVIL" => ("minecraft:anvil", 3, true),
            "WORKBENCH" => ("minecraft:crafting", 10, true),
            "ENCHANTING" => ("minecraft:enchantment", 2, true),
            "GRINDSTONE" => ("minecraft:grindstone", 3, true),
            "STONECUTTER" => ("minecraft:stonecutter", 2, true),
            "SMITHING" => ("minecraft:smithing", 4, true),
            "LOOM" => ("minecraft:loom", 4, true),
            "CARTOGRAPHY" => ("minecraft:cartography_table", 3, true),
            _ => return None,
        };
        Some(Kind {
            id,
            size,
            gives_back,
        })
    }
}

const TYPES: &str = "CHEST, DISPENSER, DROPPER, HOPPER, SHULKER_BOX, FURNACE, SMOKER, \
    BLAST_FURNACE, BREWING, BEACON, ANVIL, WORKBENCH, ENCHANTING, GRINDSTONE, STONECUTTER, \
    SMITHING, LOOM, CARTOGRAPHY";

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

const ITEM_KEYS: &[&str] = &[
    "slot",
    "slots",
    "priority",
    "update",
    "view_requirement",
    "click_commands",
    "click_requirement",
    "left_click_commands",
    "left_click_requirement",
    "right_click_commands",
    "right_click_requirement",
    "shift_left_click_commands",
    "shift_left_click_requirement",
    "shift_right_click_commands",
    "shift_right_click_requirement",
    "middle_click_commands",
    "middle_click_requirement",
];

impl Menu {
    /// Reads a menu file. The menu is `None` when nothing can be made of it; mistakes in it
    /// are listed either way.
    pub fn read(name: &str, text: &str, mode: Mode) -> (Option<Menu>, Vec<String>) {
        let file = match yaml::parse(text) {
            Ok(file) => file,
            Err(e) => return (None, vec![e]),
        };
        let problems = Problems::default();
        let menu = Menu::read_root(name, &Node::root(&file, &problems), mode);
        (menu, problems.into_list())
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
        if crate::template::argument_at(&format!("{name}}}")).is_none() {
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
            let requirement = (entry.is_section() && entry.get("requirements").is_some())
                .then(|| Requirements::read(&entry, mode));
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
    match node.text()?.trim() {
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

fn read_items(root: &Node<'_>, kind: &Kind, mode: Mode) -> (Vec<Item>, Vec<Vec<usize>>) {
    let mut slots: Vec<Vec<(i64, usize)>> = vec![Vec::new(); kind.size];
    let mut items = Vec::new();
    let known = [ITEM_KEYS, item::KEYS].concat();
    for (key, node) in root.get("items").map(|n| n.entries()).unwrap_or_default() {
        if !node.is_section() {
            node.problem("an item with keys is expected");
            continue;
        }
        node.only(&known);
        let at = read_slots(&node);
        if at.is_empty() {
            node.problem("the item has no `slot` and is not shown");
            continue;
        }
        let priority = node.get("priority").and_then(|n| n.number()).unwrap_or(1);
        for slot in at {
            match slots.get_mut(slot) {
                Some(list) => list.push((priority, items.len())),
                None => node.problem(format_args!(
                    "slot {slot} is outside of the menu, whose last slot is {}",
                    kind.size - 1
                )),
            }
        }
        let look = Look::read(&node, mode);
        if let Some(Material::Foreign(prefix)) = look.material.as_static().map(Material::parse) {
            node.problem(format_args!(
                "`{prefix}` items come from a plugin or format Soulshale does not have; STONE is shown"
            ));
        }
        items.push(Item {
            update: node.bool_of("update", false),
            view: read_view(&node, mode),
            look,
            clicks: Clicks {
                any: read_click(&node, "", mode),
                left: read_click(&node, "left_", mode),
                right: read_click(&node, "right_", mode),
                shift_left: read_click(&node, "shift_left_", mode),
                shift_right: read_click(&node, "shift_right_", mode),
                middle: read_click(&node, "middle_", mode),
            },
            key,
        });
    }
    let slots = slots
        .into_iter()
        .map(|mut list| {
            // Stable: of two with the same priority, the first in the file wins.
            list.sort_by_key(|(priority, _)| *priority);
            list.into_iter().map(|(_, item)| item).collect()
        })
        .collect();
    (items, slots)
}

/// `slot: 5` and `slots: [0, 2-4]`.
fn read_slots(node: &Node<'_>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for key in ["slot", "slots"] {
        let Some(list) = node.get(key) else { continue };
        for text in list.texts() {
            let (from, to) = text.split_once('-').unwrap_or((&text, &text));
            match (from.trim().parse::<usize>(), to.trim().parse::<usize>()) {
                (Ok(from), Ok(to)) if from <= to && to <= 10 * MAX_SIZE => {
                    for slot in from..=to {
                        if !out.contains(&slot) {
                            out.push(slot);
                        }
                    }
                }
                _ => list.problem(format_args!("`{text}` is no slot and no range like `0-8`")),
            }
        }
    }
    out
}

/// View requirements are checked at every refresh, so their commands may not cause another.
fn read_view(node: &Node<'_>, mode: Mode) -> Option<Requirements> {
    let list = node.get("view_requirement")?;
    let mut requirement = Requirements::read(&list, mode);
    let mut dropped = false;
    let checks = requirement.checks.iter_mut();
    for commands in checks
        .flat_map(|c| [&mut c.success, &mut c.deny])
        .chain([&mut requirement.deny])
    {
        commands.retain(|step| {
            let loops = matches!(step.action, Action::Refresh | Action::Open(_));
            dropped |= loops;
            !loops
        });
    }
    if dropped {
        list.problem(
            "[refresh] and [openmenu] are skipped here: every refresh would cause the next",
        );
    }
    Some(requirement)
}

fn read_click(node: &Node<'_>, prefix: &str, mode: Mode) -> Option<OnClick> {
    let commands = format!("{prefix}click_commands");
    let requirement = format!("{prefix}click_requirement");
    if node.get(&commands).is_none() {
        if node.get(&requirement).is_some() {
            node.problem(format_args!(
                "`{requirement}` has no effect without `{commands}`"
            ));
        }
        return None;
    }
    Some(OnClick {
        requirement: node.get(&requirement).map(|n| Requirements::read(&n, mode)),
        commands: actions::read(node, &commands, mode),
    })
}

/// Fills the arguments of a menu from the words of a command: the last one takes the rest.
/// `None` when there are too few.
pub fn fill_args(args: &[Arg], words: &[String]) -> Option<BTreeMap<String, String>> {
    if words.len() < args.len() {
        return None;
    }
    let mut out = BTreeMap::new();
    for (i, arg) in args.iter().enumerate() {
        let last = i + 1 == args.len();
        let value = if last {
            words.get(i..)?.join(" ")
        } else {
            words.get(i)?.clone()
        };
        out.insert(arg.name.clone(), value);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Menu, Vec<String>) {
        let (menu, problems) = Menu::read("test", text, Mode::Auto);
        (menu.unwrap_or_else(|| panic!("{problems:?}")), problems)
    }

    #[test]
    fn a_small_menu_gets_the_defaults() {
        let (menu, problems) = read(
            "menu_title: '&8Hi'\nopen_command: /Hi\nitems:\n  a: {material: STONE, slot: 4}\n",
        );
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(menu.kind.size, 54);
        assert_eq!(menu.commands, ["hi"]);
        assert!(menu.register && menu.permission.is_none());
        assert_eq!((menu.refresh, menu.update), (None, None));
        assert_eq!(menu.slots[4], [0]);
    }

    #[test]
    fn slots_ranges_and_priorities() {
        let (menu, problems) = read(
            "size: 9\nitems:\n\
             \x20 low: {material: STONE, slots: [0-3, 5], priority: 5}\n\
             \x20 high: {material: STONE, slot: 2, priority: 0}\n\
             \x20 same: {material: STONE, slot: 3, priority: 5}\n",
        );
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(menu.slots[2], [1, 0]);
        assert_eq!(menu.slots[3], [0, 2]);
        assert_eq!(menu.slots[4], Vec::<usize>::new());
    }

    #[test]
    fn mistakes_are_listed_and_the_rest_works() {
        let (menu, problems) = read(
            "size: 10\nopen_command: [a b, ok]\nopen_permission: 'a b'\nitems:\n\
             \x20 a: {material: STONE, slot: 99}\n\
             \x20 b: {material: STONE}\n\
             \x20 c: {material: hdb-5, slot: 1, click_requirement: {requirements: {}}}\n\
             \x20 d: {material: STONE, slots: [3-1], slot: 2}\n",
        );
        assert_eq!(menu.kind.size, 18);
        assert_eq!(menu.commands, ["ok"]);
        assert_eq!(menu.permission.as_deref(), Some("soulmenus.menu.test"));
        assert_eq!(menu.items.len(), 3);
        assert_eq!(problems.len(), 8, "{problems:#?}");
    }

    #[test]
    fn unknown_windows_are_refused() {
        let (menu, problems) = Menu::read("x", "inventory_type: MERCHANT\nitems: {}\n", Mode::Auto);
        assert!(menu.is_none());
        assert!(problems[0].contains("MERCHANT"));
    }

    #[test]
    fn click_commands_answer_every_click() {
        let (menu, _) = read(
            "items:\n\
             \x20 a: {material: STONE, slot: 0, click_commands: ['[close]'], left_click_commands: ['[refresh]']}\n\
             \x20 b: {material: STONE, slot: 1, left_click_commands: ['[refresh]']}\n",
        );
        let action = |item: usize, click| {
            menu.items[item]
                .clicks
                .on(click)
                .map(|c| c.commands[0].action.clone())
        };
        assert_eq!(action(0, Click::Left), Some(Action::Close));
        assert_eq!(action(0, Click::Key), Some(Action::Close));
        assert_eq!(action(1, Click::Left), Some(Action::Refresh));
        assert_eq!(action(1, Click::Right), None);
    }

    #[test]
    fn view_requirements_cannot_loop() {
        let (menu, problems) = read(
            "items:\n  a:\n    material: STONE\n    slot: 0\n    view_requirement:\n\
             \x20     requirements:\n        x: {type: perm, permission: a, deny_commands: ['[refresh]', '[message] x']}\n",
        );
        assert_eq!(problems.len(), 1, "{problems:?}");
        let view = menu.items[0].view.as_ref().unwrap();
        assert_eq!(view.checks[0].deny.len(), 1);
    }

    #[test]
    fn arguments_with_and_without_requirements() {
        let (menu, _) = read(
            "args:\n  who:\n    requirements:\n      a: {type: is object, input: '{who}', object: player}\n  why:\nitems: {}\n",
        );
        let names: Vec<_> = menu.args.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["who", "why"]);
        assert!(menu.args[0].requirement.is_some() && menu.args[1].requirement.is_none());
        let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let args = fill_args(&menu.args, &words("Alex was very rude")).unwrap();
        assert_eq!((&*args["who"], &*args["why"]), ("Alex", "was very rude"));
        assert_eq!(fill_args(&menu.args, &words("Alex")), None);
        assert_eq!(fill_args(&[], &[]), Some(BTreeMap::new()));
    }

    #[test]
    fn the_menus_of_deluxemenus_load() {
        // Set DELUXEMENUS to the folder with its example menus to check them.
        let Ok(folder) = std::env::var("DELUXEMENUS") else {
            return;
        };
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if !path.to_string_lossy().ends_with("_menu.yml") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let (menu, problems) = Menu::read("x", &text, Mode::Auto);
            println!("{}: {problems:#?}", path.display());
            assert!(menu.is_some());
        }
    }
}
