//! The keys of an item that say how it looks.

use crate::logic::markup::{Markup, Mode};
use crate::logic::names;
use crate::logic::template::Template;
use crate::logic::yaml::Node;

/// Where the lore of a menu goes on an item that has its own (one the viewer holds).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoreMode {
    #[default]
    Override,
    /// Above the item's own.
    Top,
    /// Below the item's own.
    Bottom,
    /// The item keeps its own; an item without lore gets the menu's.
    Ignore,
}

/// The look of a menu item.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub material: Template,
    pub(super) amount: u32,
    pub(super) dynamic_amount: Option<Template>,
    pub(super) name: Option<Markup>,
    pub(super) lore: Vec<Markup>,
    pub(super) lore_mode: LoreMode,
    pub(super) model_data: Option<Template>,
    pub(super) model: ModelData,
    pub(super) damage: Option<Template>,
    pub(super) enchantments: Vec<(String, u32)>,
    pub(super) unbreakable: bool,
    pub(super) hidden: Vec<&'static str>,
    pub(super) hide_tooltip: Option<Template>,
    pub(super) glint: Option<Template>,
    pub(super) rarity: Option<Template>,
    pub(super) tooltip_style: Option<Template>,
    pub(super) item_model: Option<Template>,
    pub(super) trim: Option<(Template, Template)>,
    pub(super) banner: Vec<(String, String)>,
    pub(super) base_color: Option<String>,
    pub(super) effects: Vec<(String, i32, u8)>,
    pub(super) color: Option<Template>,
    pub(super) light: Option<Template>,
    /// Custom data: key, value and the suffix of its number type (`None`: text).
    pub(super) data: Vec<(String, Template, Option<&'static str>)>,
    /// Components as SNBT.
    pub(super) components: Vec<(String, Template)>,
}

#[derive(Clone, Debug, Default)]
pub struct ModelData {
    pub floats: Vec<Template>,
    pub flags: Vec<Template>,
    pub strings: Vec<Template>,
    pub colors: Vec<Template>,
}

impl ModelData {
    pub fn read(node: &Node<'_>) -> ModelData {
        node.only(&["floats", "flags", "strings", "colors"]);
        let list = |key: &str| {
            node.get(key)
                .map(|n| n.texts().iter().map(|t| Template::parse(t)).collect())
                .unwrap_or_default()
        };
        ModelData {
            floats: list("floats"),
            flags: list("flags"),
            strings: list("strings"),
            colors: list("colors"),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.floats.is_empty()
            && self.flags.is_empty()
            && self.strings.is_empty()
            && self.colors.is_empty()
    }
}

/// The keys of [`Look::read`].
pub const KEYS: &[&str] = &[
    "material",
    "amount",
    "dynamic_amount",
    "display_name",
    "lore",
    "lore_append_mode",
    "model_data",
    "model_data_component",
    "damage",
    "data",
    "enchantments",
    "unbreakable",
    "item_flags",
    "hide_attributes",
    "hide_enchantments",
    "hide_unbreakable",
    "hide_tooltip",
    "enchantment_glint_override",
    "rarity",
    "tooltip_style",
    "item_model",
    "trim_material",
    "trim_pattern",
    "banner_meta",
    "base_color",
    "potion_effects",
    "rgb",
    "light_level",
    "nbt_string",
    "nbt_strings",
    "nbt_byte",
    "nbt_bytes",
    "nbt_short",
    "nbt_shorts",
    "nbt_int",
    "nbt_ints",
    "components",
];

impl Look {
    pub fn read(node: &Node<'_>, mode: Mode) -> Look {
        let template = |key: &str| Some(Template::parse(&node.text_of(key)?));
        let mut look = Look {
            material: match node.get("material") {
                Some(n) => Template::parse(&n.text().unwrap_or_default()),
                None => {
                    node.problem("`material` is missing; STONE is shown");
                    Template::parse("STONE")
                }
            },
            amount: node.get("amount").and_then(|n| n.number()).unwrap_or(1),
            dynamic_amount: template("dynamic_amount"),
            name: node
                .text_of("display_name")
                .map(|t| Markup::parse(&t, mode)),
            lore: node
                .get("lore")
                .map(|n| n.texts())
                .unwrap_or_default()
                .iter()
                .flat_map(|t| t.split('\n'))
                .map(|t| Markup::parse(t, mode))
                .collect(),
            model_data: template("model_data"),
            model: node
                .get("model_data_component")
                .map(|n| ModelData::read(&n))
                .unwrap_or_default(),
            damage: template("damage").or_else(|| template("data")),
            unbreakable: node.bool_of("unbreakable", false),
            hide_tooltip: template("hide_tooltip"),
            glint: template("enchantment_glint_override"),
            rarity: template("rarity"),
            tooltip_style: template("tooltip_style"),
            item_model: template("item_model"),
            base_color: node.text_of("base_color").map(|c| c.trim().to_lowercase()),
            color: template("rgb"),
            light: template("light_level"),
            ..Look::default()
        };
        if let Some(n) = node.get("lore_append_mode") {
            look.lore_mode = match n.text().unwrap_or_default().to_ascii_uppercase().as_str() {
                "OVERRIDE" => LoreMode::Override,
                "TOP" => LoreMode::Top,
                "BOTTOM" => LoreMode::Bottom,
                "IGNORE" => LoreMode::Ignore,
                _ => {
                    n.problem("use OVERRIDE, TOP, BOTTOM or IGNORE");
                    LoreMode::Override
                }
            };
        }
        look.trim = match (template("trim_material"), template("trim_pattern")) {
            (Some(material), Some(pattern)) => Some((material, pattern)),
            (None, None) => None,
            _ => {
                node.problem("a trim needs both `trim_material` and `trim_pattern`");
                None
            }
        };
        look.read_lists(node);
        look
    }

    fn read_lists(&mut self, node: &Node<'_>) {
        let list = |key: &str| texts_of(node, key);
        for (n, text) in list("enchantments") {
            match text.split_once(';').map(|(e, l)| (e, l.trim().parse())) {
                Some((name, Ok(level))) => {
                    self.enchantments.push((names::enchantment(name), level));
                }
                _ => n.problem(format_args!("`{text}` is not `ENCHANTMENT;level`")),
            }
        }
        for (n, text) in list("banner_meta") {
            match text.split_once(';') {
                Some((color, pattern)) => self
                    .banner
                    .push((color.trim().to_lowercase(), names::pattern(pattern))),
                None => n.problem(format_args!("`{text}` is not `COLOR;PATTERN`")),
            }
        }
        for (n, text) in list("potion_effects") {
            let mut parts = text.split(';').map(str::trim);
            let effect = parts.next().map(names::effect);
            let duration = parts.next().and_then(|d| d.parse().ok());
            let amplifier = parts.next().and_then(|a| a.parse().ok());
            match (effect, duration, amplifier, parts.next()) {
                (Some(effect), Some(duration), Some(amplifier), None) => {
                    self.effects.push((effect, duration, amplifier));
                }
                _ => n.problem(format_args!("`{text}` is not `EFFECT;ticks;amplifier`")),
            }
        }
        for (n, flag) in list("item_flags") {
            let hidden = names::hidden_by(&flag);
            if hidden.is_empty() {
                n.problem(format_args!("`{flag}` is no item flag"));
            }
            self.hidden.extend(hidden);
        }
        for (key, flag) in [
            ("hide_attributes", "HIDE_ATTRIBUTES"),
            ("hide_enchantments", "HIDE_ENCHANTS"),
            ("hide_unbreakable", "HIDE_UNBREAKABLE"),
        ] {
            if node.bool_of(key, false) {
                self.hidden.extend(names::hidden_by(flag));
            }
        }
        self.read_data(node);
    }

    /// Custom data and components.
    fn read_data(&mut self, node: &Node<'_>) {
        for (key, suffix) in [
            ("nbt_string", None),
            ("nbt_strings", None),
            ("nbt_byte", Some("b")),
            ("nbt_bytes", Some("b")),
            ("nbt_short", Some("s")),
            ("nbt_shorts", Some("s")),
            ("nbt_int", Some("")),
            ("nbt_ints", Some("")),
        ] {
            for (n, text) in texts_of(node, key) {
                match text.split_once(':') {
                    Some((name, value)) => {
                        self.data
                            .push((name.trim().to_owned(), Template::parse(value), suffix));
                    }
                    None => n.problem(format_args!("`{text}` is not `key:value`")),
                }
            }
        }
        if let Some(section) = node.get("components") {
            for (name, value) in section.entries() {
                if let Some(snbt) = value.text() {
                    self.components
                        .push((names::resource(&name), Template::parse(&snbt)));
                }
            }
        }
    }
}

/// The texts of a list, each with its place for reports.
fn texts_of<'y>(node: &Node<'y>, key: &str) -> Vec<(Node<'y>, String)> {
    node.get(key)
        .map(|n| {
            let texts = n.texts();
            texts.into_iter().map(|t| (n.clone(), t)).collect()
        })
        .unwrap_or_default()
}
