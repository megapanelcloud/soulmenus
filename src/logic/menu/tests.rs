use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::logic::actions::Action;
use crate::logic::markup::{Markup, Mode};

fn read(text: &str) -> (Menu, Vec<String>) {
    let (menu, problems) = Menu::read("test", text, Mode::Auto);
    (menu.unwrap_or_else(|| panic!("{problems:?}")), problems)
}

#[test]
fn a_small_menu_gets_the_defaults() {
    let (menu, problems) =
        read("menu_title: '&8Hi'\nopen_command: /Hi\nitems:\n  a: {material: STONE, slot: 4}\n");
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

#[test]
fn what_cannot_be_read_protects_the_menu() {
    let (menu, problems) = read(
        "open_permission: [a, b]\nargs:\n  who:\n    requirement:\n      x: {type: perm, permission: a}\n  why: {}\nitems: {}\n",
    );
    assert_eq!(menu.permission.as_deref(), Some("soulmenus.menu.test"));
    let requirement = menu.args[0].requirement.as_ref().unwrap();
    assert!(!requirement.met(|_| Some(true), |_| {}));
    assert!(menu.args[1].requirement.is_none());
    assert!(!problems.is_empty());
}

#[test]
fn twins_replace_texts_and_commands_for_their_language() {
    let (menu, problems) = read(
        "menu_title: Hello\nmenu_title_de: Hallo\nsize: 9\nitems:\n  a:\n    material: STONE\n    slot: 0\n\
         \x20   display_name: Buy\n    display_name_de: Kaufen\n\
         \x20   click_commands: ['[message] no']\n    click_commands_de: ['[message] nein']\n",
    );
    assert_eq!(problems, Vec::<String>::new());
    let menu = Arc::new(menu);
    let german = menu.in_language("de");
    assert!(!Arc::ptr_eq(&menu, &german));
    assert!(Arc::ptr_eq(&menu, &menu.in_language("fr")));
    assert!(german.is_of(&menu) && menu.is_of(&menu));
    assert_eq!(german.title, Markup::parse("Hallo", Mode::Auto));
    assert_eq!(menu.title, Markup::parse("Hello", Mode::Auto));
    let commands = |menu: &Menu| format!("{:?}", menu.items[0].clicks.any);
    assert!(commands(&german).contains("nein") && !commands(&menu).contains("nein"));
}

#[test]
fn keys_that_only_look_like_twins_are_still_reported() {
    let (menu, problems) = read("size_de: 9\nitems:\n  a: {material: STONE, slot: 0}\n");
    assert!(menu.variants.is_empty());
    assert!(
        problems.iter().any(|p| p.contains("size_de")),
        "{problems:?}"
    );
}

#[test]
fn the_examples_speak_german_too() {
    for (name, text) in crate::storage::EXAMPLES {
        let (menu, problems) = Menu::read(name, text, Mode::Auto);
        assert_eq!(problems, Vec::<String>::new(), "{name}");
        assert!(
            menu.is_some_and(|m| m.variants.contains_key("de")),
            "{name}"
        );
    }
}
