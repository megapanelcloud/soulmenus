//! Reads the items of a menu.

use super::{Clicks, Item, Kind, MAX_SIZE, OnClick};
use crate::logic::actions::{self, Action};
use crate::logic::items::{self, Look, Material};
use crate::logic::markup::Mode;
use crate::logic::requirement::Requirements;
use crate::logic::yaml::Node;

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

pub(super) fn read_items(root: &Node<'_>, kind: &Kind, mode: Mode) -> (Vec<Item>, Vec<Vec<usize>>) {
    let mut slots: Vec<Vec<(i64, usize)>> = vec![Vec::new(); kind.size];
    let mut items = Vec::new();
    let known = [ITEM_KEYS, items::KEYS].concat();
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
