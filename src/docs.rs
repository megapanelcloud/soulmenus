//! The examples in the documentation are read by the plugin itself, so that they stay right.

use crate::logic::actions;
use crate::logic::markup::Mode;
use crate::logic::menu::Menu;

const MENUS: &str = include_str!("../docs/MENUS.md");
const README: &str = include_str!("../README.md");

fn yaml_blocks(text: &str) -> Vec<&str> {
    text.split("```yaml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect()
}

/// A whole menu, or the keys of an item as a menu.
fn as_menu(block: &str) -> String {
    let has = |key: &str| block.lines().any(|l| l.starts_with(key));
    if has("items:") {
        return block.to_owned();
    }
    let mut out = "size: 9\nitems:\n  example:\n".to_owned();
    if !has("slot") {
        out.push_str("    slot: 0\n");
    }
    if !has("material:") {
        out.push_str("    material: STONE\n");
    }
    for line in block.lines() {
        out.push_str(&format!("    {line}\n"));
    }
    out
}

#[test]
fn yaml_examples_have_no_problems() {
    let blocks = [yaml_blocks(MENUS), yaml_blocks(README)].concat();
    assert!(blocks.len() >= 9, "{}", blocks.len());
    for block in blocks {
        let (menu, problems) = Menu::read("example", &as_menu(block), Mode::Auto);
        assert_eq!(problems, Vec::<String>::new(), "{block}");
        assert!(menu.is_some(), "{block}");
    }
}

#[test]
fn actions_in_the_table_exist() {
    let rows: Vec<&str> = MENUS.lines().filter(|l| l.starts_with("| `[")).collect();
    assert_eq!(rows.len(), 28);
    assert!(README.contains("- 28 click actions"));
    for row in rows {
        let example = row.split('`').nth(1).unwrap();
        actions::parse(example, Mode::Auto).unwrap_or_else(|e| panic!("{example}: {e}"));
        // The other names of the action: also `[name]`.
        for name in row.split("lso `[").skip(1) {
            let name = name.split(']').next().unwrap();
            let text = example.split_once(']').unwrap().1;
            actions::parse(&format!("[{name}]{text}"), Mode::Auto)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}

#[test]
fn requirement_types_in_the_table_exist() {
    let table = MENUS
        .split("| `type` |")
        .nth(1)
        .unwrap()
        .split("\n\n")
        .next()
        .unwrap();
    let mut count = 0;
    for row in table.lines().skip(2) {
        for name in row.split('|').nth(1).unwrap().split('`').skip(1).step_by(2) {
            let text = as_menu(&format!(
                "view_requirement:\n  requirements:\n    check:\n      type: '{name}'\n"
            ));
            let (_, problems) = Menu::read("example", &text, Mode::Auto);
            assert!(
                !problems.iter().any(|p| p.contains("is unknown")),
                "{name}: {problems:?}"
            );
            count += 1;
        }
    }
    assert!(count >= 20, "{count}");
}
