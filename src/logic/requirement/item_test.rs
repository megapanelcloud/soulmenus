//! Reads the keys of `has item`.

use super::ItemTest;
use crate::logic::items::ModelData;
use crate::logic::markup::{Markup, Mode};
use crate::logic::template::Template;
use crate::logic::yaml::Node;

impl ItemTest {
    pub(super) fn read(node: &Node<'_>, mode: Mode, common: &[&str]) -> ItemTest {
        node.only(
            &[
                common,
                &[
                    "material",
                    "amount",
                    "data",
                    "durability",
                    "damage",
                    "name",
                    "lore",
                    "strict",
                    "armor",
                    "offhand",
                    "model_data",
                    "modeldata",
                    "model_data_component",
                    "name_contains",
                    "name_ignorecase",
                    "lore_contains",
                    "lore_ignorecase",
                ],
            ]
            .concat(),
        );
        let template = |key: &str| Some(Template::parse(&node.text_of(key)?));
        ItemTest {
            material: template("material"),
            amount: template("amount"),
            damage: template("damage")
                .or_else(|| template("durability"))
                .or_else(|| template("data")),
            model_data: template("model_data").or_else(|| template("modeldata")),
            model: node
                .get("model_data_component")
                .map(|n| ModelData::read(&n))
                .unwrap_or_default(),
            name: node.text_of("name").map(|t| Markup::parse(&t, mode)),
            name_contains: node.bool_of("name_contains", false),
            name_ignore_case: node.bool_of("name_ignorecase", false),
            lore: node
                .get("lore")
                .map(|n| n.texts())
                .unwrap_or_default()
                .iter()
                .map(|t| Markup::parse(t, mode))
                .collect(),
            lore_contains: node.bool_of("lore_contains", false),
            lore_ignore_case: node.bool_of("lore_ignorecase", false),
            strict: node.bool_of("strict", false),
            armor: node.bool_of("armor", false),
            offhand: node.bool_of("offhand", false),
        }
    }
}
