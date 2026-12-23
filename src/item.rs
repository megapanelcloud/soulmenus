//! How a menu item looks: read from the file, filled in for a viewer ([`Rendered`], plain data
//! that compares) and made into a stack.

use soulshale_plugin::{
    Color, CustomModelData, Effect, ItemMeta, ItemStack, Key, Potion, Profile, Rarity, Result, Text,
};

use crate::markup::{Markup, Mode, upright};
use crate::names;
use crate::snbt::quote;
use crate::template::{Template, Values};
use crate::yaml::Node;

/// What an item is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Material {
    Nothing,
    Item(String),
    /// A player's head by name or UUID.
    Head(String),
    /// A head by its Base64 `textures` value.
    Skin(String),
    /// A whole stack as SNBT.
    Stack(String),
    /// What the viewer holds or wears in a slot.
    Worn(&'static str),
    Water,
    /// An item of a plugin that does not exist here.
    Foreign(String),
}

/// Prefixes for items of Bukkit plugins, and for stacks in Bukkit's own format.
const FOREIGN: &[&str] = &[
    "hdb-",
    "headdb-",
    "itemsadder-",
    "oraxen-",
    "nexo-",
    "mmoitems-",
    "craftengine-",
    "executableitems-",
    "executableblocks-",
    "score-",
    "simpleitemgenerator-",
    "itemedit-",
    "stack-",
];

impl Material {
    pub fn parse(text: &str) -> Material {
        let text = text.trim();
        let text = strip(text, "placeholder").unwrap_or(text).trim();
        if let Some(name) = strip(text, "head") {
            return Material::Head(name.trim().to_owned());
        }
        if let Some(value) = strip(text, "basehead") {
            return Material::Skin(value.trim().to_owned());
        }
        if let Some(id) = strip(text, "texture") {
            return Material::Skin(skin_of_texture(id.trim()));
        }
        if let Some(snbt) = strip(text, "snbt") {
            return Material::Stack(snbt.trim().to_owned());
        }
        let lower = text.to_lowercase();
        if let Some(prefix) = FOREIGN.iter().find(|p| lower.starts_with(**p)) {
            return Material::Foreign((*prefix).to_owned());
        }
        match lower.as_str() {
            "" | "air" | "minecraft:air" => Material::Nothing,
            "main_hand" => Material::Worn("weapon.mainhand"),
            "off_hand" => Material::Worn("weapon.offhand"),
            "armor_helmet" => Material::Worn("armor.head"),
            "armor_chestplate" => Material::Worn("armor.chest"),
            "armor_leggings" => Material::Worn("armor.legs"),
            "armor_boots" => Material::Worn("armor.feet"),
            "water_bottle" => Material::Water,
            _ => Material::Item(names::resource(text)),
        }
    }
}

/// `head-Alex` and the older `head;Alex`.
fn strip<'t>(text: &'t str, prefix: &str) -> Option<&'t str> {
    let head = text.get(..prefix.len())?;
    let rest = text.get(prefix.len()..)?;
    (head.eq_ignore_ascii_case(prefix))
        .then(|| rest.strip_prefix(['-', ';']))
        .flatten()
}

/// The `textures` value of a skin on Mojang's texture server.
fn skin_of_texture(id: &str) -> String {
    let id: String = id.chars().filter(char::is_ascii_hexdigit).collect();
    base64(&format!(
        r#"{{"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/{id}"}}}}}}"#
    ))
}

fn base64(text: &str) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let byte = |i: usize| chunk.get(i).copied().map_or(0, u32::from);
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                let digit = (bits >> (18 - 6 * i)) & 63;
                DIGITS.get(digit as usize).copied().map_or('=', char::from)
            } else {
                '='
            });
        }
    }
    out
}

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
    amount: u32,
    dynamic_amount: Option<Template>,
    name: Option<Markup>,
    lore: Vec<Markup>,
    lore_mode: LoreMode,
    model_data: Option<Template>,
    model: ModelData,
    damage: Option<Template>,
    enchantments: Vec<(String, u32)>,
    unbreakable: bool,
    hidden: Vec<&'static str>,
    hide_tooltip: Option<Template>,
    glint: Option<Template>,
    rarity: Option<Template>,
    tooltip_style: Option<Template>,
    item_model: Option<Template>,
    trim: Option<(Template, Template)>,
    banner: Vec<(String, String)>,
    base_color: Option<String>,
    effects: Vec<(String, i32, u8)>,
    color: Option<Template>,
    light: Option<Template>,
    /// Custom data: key, value and the suffix of its number type (`None`: text).
    data: Vec<(String, Template, Option<&'static str>)>,
    /// Components as SNBT.
    components: Vec<(String, Template)>,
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

    fn is_empty(&self) -> bool {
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
        let list = |key: &str| {
            node.get(key)
                .map(|n| {
                    let texts = n.texts();
                    texts
                        .into_iter()
                        .map(|t| (n.clone(), t))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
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
            for (n, text) in list(key) {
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

    /// The look for a viewer.
    pub fn render(&self, values: &dyn Values, viewer: &dyn Wearer, straight: bool) -> Rendered {
        let material = Material::parse(&self.material.render_line(values));
        let is_water = material == Material::Water;
        let mut meta = ItemMeta::new();
        let base = match material {
            Material::Nothing => return Rendered::default(),
            Material::Item(id) => Base::Item(id),
            Material::Head(name) => {
                meta = meta.profile(&viewer.profile(&name));
                Base::Item("minecraft:player_head".to_owned())
            }
            Material::Skin(value) => {
                meta = meta.profile(&Profile::textures(value));
                Base::Item("minecraft:player_head".to_owned())
            }
            Material::Stack(snbt) => Base::Copy(snbt),
            Material::Worn(slot) => match viewer.worn(slot) {
                Some(snbt) => Base::Copy(snbt),
                None => return Rendered::default(),
            },
            Material::Water => Base::Item("minecraft:potion".to_owned()),
            Material::Foreign(_) => Base::Item("minecraft:stone".to_owned()),
        };
        let id = match &base {
            Base::Item(id) => id.as_str(),
            _ => "",
        };
        let straighten = |text: Text| if straight { upright(&text) } else { text };
        if let Some(name) = &self.name {
            meta = meta.name(straighten(name.text(values)));
        }
        if !self.lore.is_empty() {
            let lines = self.lore.iter().flat_map(|l| l.lines(values));
            meta = meta.lore(lines.map(straighten));
        }
        for (enchantment, level) in &self.enchantments {
            meta = if id == "minecraft:enchanted_book" {
                meta.store_enchant(enchantment, *level)
            } else {
                meta.enchant(enchantment, *level)
            };
        }
        for component in &self.hidden {
            meta = meta.hide(component);
        }
        if self.unbreakable {
            meta = meta.unbreakable();
        }
        meta = self.look_of_type(meta, id, is_water, values);
        meta = self.look_of_model(meta, values);
        // The SDK leaves out the namespace of some names.
        let mut components: Vec<(String, String)> = meta
            .components()
            .into_iter()
            .map(|(name, snbt)| (names::resource(&name), snbt))
            .collect();
        if !self.data.is_empty() {
            components.push(("minecraft:custom_data".to_owned(), self.custom_data(values)));
        }
        for (name, snbt) in &self.components {
            components.push((name.clone(), snbt.render_json(values)));
        }
        let lore = components
            .iter()
            .position(|(name, _)| name == "minecraft:lore")
            .map(|at| (self.lore_mode, components.remove(at).1));
        let count = self
            .dynamic_amount
            .as_ref()
            .and_then(|t| t.render(values).trim().parse::<f64>().ok())
            .map_or(self.amount, |n| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let n = n as u32;
                n
            });
        Rendered {
            base,
            count: count.max(1),
            components,
            lore,
        }
    }

    /// What only some kinds of items have.
    fn look_of_type(
        &self,
        mut meta: ItemMeta,
        id: &str,
        is_water: bool,
        values: &dyn Values,
    ) -> ItemMeta {
        let color = self
            .color
            .as_ref()
            .and_then(|t| parse_color(&t.render(values)));
        let potion = matches!(
            id,
            "minecraft:potion"
                | "minecraft:splash_potion"
                | "minecraft:lingering_potion"
                | "minecraft:tipped_arrow"
        );
        if is_water || !self.effects.is_empty() || (potion && color.is_some()) {
            let mut contents = if is_water {
                Potion::of("minecraft:water")
            } else {
                Potion::custom()
            };
            for (effect, duration, amplifier) in &self.effects {
                contents = contents.effect(Effect::new(effect, *amplifier, *duration));
            }
            if let Some(color) = color {
                contents = contents.color(color);
            }
            meta = meta.potion(&contents);
        } else if let Some(color) = color {
            meta = if id == "minecraft:firework_star" {
                let snbt = format!("{{shape:\"small_ball\",colors:[I;{}]}}", color.value());
                meta.component("minecraft:firework_explosion", snbt)
            } else {
                meta.color(color)
            };
        }
        if let Some((material, pattern)) = &self.trim {
            let snbt = format!(
                "{{material:{},pattern:{}}}",
                quote(&names::resource(&material.render(values))),
                quote(&names::resource(&pattern.render(values)))
            );
            meta = meta.component("minecraft:trim", snbt);
        }
        if !self.banner.is_empty() {
            let layers: Vec<String> = self
                .banner
                .iter()
                .map(|(color, pattern)| {
                    format!("{{pattern:{},color:{}}}", quote(pattern), quote(color))
                })
                .collect();
            meta = meta.component(
                "minecraft:banner_patterns",
                format!("[{}]", layers.join(",")),
            );
        }
        if let Some(color) = &self.base_color {
            meta = meta.component("minecraft:base_color", quote(color));
        }
        if let Some(level) = &self.light {
            let snbt = format!("{{level:{}}}", quote(level.render(values).trim()));
            meta = meta.component("minecraft:block_state", snbt);
        }
        if let Some(damage) = &self.damage
            && let Ok(damage) = damage.render(values).trim().parse()
            && damage > 0
        {
            meta = meta.damage(damage);
        }
        meta
    }

    /// How the client draws the item.
    fn look_of_model(&self, mut meta: ItemMeta, values: &dyn Values) -> ItemMeta {
        let simple = self
            .model_data
            .as_ref()
            .and_then(|t| t.render(values).trim().parse().ok());
        if simple.is_some() || !self.model.is_empty() {
            let mut data = CustomModelData::new();
            if let Some(n) = simple {
                data = data.float(n);
            }
            for value in &self.model.floats {
                data = data.float(value.render(values).trim().parse().unwrap_or(0.0));
            }
            for value in &self.model.flags {
                data = data.flag(is_true(&value.render(values)));
            }
            for value in &self.model.strings {
                data = data.string(value.render(values));
            }
            for value in &self.model.colors {
                if let Some(color) = parse_color(&value.render(values)) {
                    data = data.color(color);
                }
            }
            meta = meta.model_data(&data);
        }
        let text = |t: &Option<Template>| {
            t.as_ref()
                .map(|t| t.render(values).trim().to_owned())
                .filter(|t| !t.is_empty())
        };
        if text(&self.hide_tooltip).is_some_and(|t| is_true(&t)) {
            meta = meta.hide_tooltip();
        }
        if let Some(glint) = text(&self.glint) {
            meta = meta.glint(is_true(&glint));
        }
        if let Some(rarity) = text(&self.rarity) {
            meta = match rarity.to_ascii_lowercase().as_str() {
                "common" => meta.rarity(Rarity::Common),
                "uncommon" => meta.rarity(Rarity::Uncommon),
                "rare" => meta.rarity(Rarity::Rare),
                "epic" => meta.rarity(Rarity::Epic),
                _ => meta,
            };
        }
        if let Some(style) = text(&self.tooltip_style) {
            meta = meta.tooltip_style(&names::resource(&style));
        }
        if let Some(model) = text(&self.item_model) {
            meta = meta.model(&names::resource(&model));
        }
        meta
    }

    fn custom_data(&self, values: &dyn Values) -> String {
        let entries: Vec<String> = self
            .data
            .iter()
            .filter_map(|(key, value, suffix)| {
                let value = value.render(values);
                let value = match suffix {
                    None => quote(&value),
                    Some(suffix) => format!("{}{suffix}", value.trim().parse::<i32>().ok()?),
                };
                Some(format!("{}:{value}", quote(key)))
            })
            .collect();
        format!("{{{}}}", entries.join(","))
    }
}

fn is_true(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "true" | "yes" | "on" | "1"
    )
}

/// `255, 128, 0` or `#ff8000`.
pub fn parse_color(text: &str) -> Option<Color> {
    let text = text.trim();
    if text.starts_with('#') {
        return Color::hex(text);
    }
    let parts: Vec<u8> = text
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    match parts.as_slice() {
        [r, g, b] => Some(Color::new(*r, *g, *b)),
        _ => None,
    }
}

/// What an item takes from its viewer besides placeholders.
pub trait Wearer {
    /// The stack in a slot as SNBT; `None` for an empty one.
    fn worn(&self, slot: &str) -> Option<String>;
    /// The profile of a head.
    fn profile(&self, name: &str) -> Profile;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Base {
    /// An empty slot.
    #[default]
    Nothing,
    Item(String),
    /// A stack as SNBT.
    Copy(String),
}

/// An item as one viewer sees it. Two that are equal look the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rendered {
    pub base: Base,
    pub count: u32,
    pub components: Vec<(String, String)>,
    pub lore: Option<(LoreMode, String)>,
}

/// The empty stack.
pub fn nothing() -> ItemStack {
    ItemStack::from_handle(soulshale_plugin::abi::item_stack::EMPTY)
}

impl Rendered {
    /// Makes the stack. What the server refuses goes to `report`; the item shows without it.
    pub fn build(&self, mut report: impl FnMut(String)) -> Result<ItemStack> {
        let stack = match &self.base {
            Base::Nothing => return Ok(nothing()),
            Base::Item(id) => match ItemStack::of(id, 1) {
                Ok(stack) => stack,
                Err(e) => {
                    report(format!("there is no item `{id}`, STONE is shown: {e}"));
                    ItemStack::of("minecraft:stone", 1)?
                }
            },
            Base::Copy(snbt) => match ItemStack::from_snbt(snbt) {
                Ok(stack) => stack,
                Err(e) => {
                    report(format!("this is no item, STONE is shown: {snbt}: {e}"));
                    ItemStack::of("minecraft:stone", 1)?
                }
            },
        };
        let mut set = |name: &str, snbt: &str| {
            if let Err(e) = stack.set_component(name, snbt) {
                report(format!("the server refuses `{name}` = {snbt}: {e}"));
            }
        };
        for (name, snbt) in &self.components {
            set(name, snbt);
        }
        if let Some((mode, lore)) = &self.lore {
            let own = stack
                .component("minecraft:lore")
                .ok()
                .filter(|own| own.trim() != "[]");
            match (mode, own) {
                (LoreMode::Override, _) | (_, None) => set("minecraft:lore", lore),
                (LoreMode::Ignore, Some(_)) => {}
                (LoreMode::Top, Some(own)) => set("minecraft:lore", &join(lore, &own)),
                (LoreMode::Bottom, Some(own)) => set("minecraft:lore", &join(&own, lore)),
            }
        }
        let most = max_stack(stack.kind()?);
        stack.set_count(self.count.min(most))?;
        Ok(stack)
    }
}

fn max_stack(kind: Key) -> u32 {
    soulshale_plugin::item_type(kind).map_or(64, |t| t.max_stack_size.max(1))
}

/// Two SNBT lists as one.
fn join(a: &str, b: &str) -> String {
    let inner = |list: &str| {
        let list = list.trim();
        list.strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
            .unwrap_or(list)
            .trim()
            .to_owned()
    };
    let parts: Vec<String> = [inner(a), inner(b)]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    format!("[{}]", parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snbt::Snbt;
    use crate::template::testing::Fixed;
    use crate::yaml::{self, Problems};

    struct Nobody;

    impl Wearer for Nobody {
        fn worn(&self, slot: &str) -> Option<String> {
            (slot == "weapon.mainhand").then(|| "{id:\"minecraft:bow\",count:1}".to_owned())
        }
        fn profile(&self, name: &str) -> Profile {
            Profile::named(name)
        }
    }

    fn look(text: &str) -> (Look, Vec<String>) {
        let file = yaml::parse(text).unwrap();
        let problems = Problems::default();
        let look = Look::read(&Node::root(&file, &problems), Mode::Auto);
        (look, problems.into_list())
    }

    fn render(text: &str, values: &[(&str, &str)]) -> Rendered {
        let (look, problems) = look(text);
        assert_eq!(problems, Vec::<String>::new(), "{text}");
        look.render(&Fixed::new(values), &Nobody, true)
    }

    fn component(item: &Rendered, name: &str) -> String {
        let snbt = &item
            .components
            .iter()
            .find(|(n, _)| n == &format!("minecraft:{name}"))
            .unwrap_or_else(|| panic!("no {name} in {item:?}"))
            .1;
        assert!(Snbt::parse(snbt).is_some(), "{name} is no SNBT: {snbt}");
        snbt.clone()
    }

    #[test]
    fn reads_the_forms_of_materials() {
        assert_eq!(
            Material::parse("DIAMOND_SWORD"),
            Material::Item("minecraft:diamond_sword".into())
        );
        assert_eq!(Material::parse("head-Alex"), Material::Head("Alex".into()));
        assert_eq!(Material::parse("HEAD;Alex"), Material::Head("Alex".into()));
        assert_eq!(
            Material::parse("basehead-eyJ0"),
            Material::Skin("eyJ0".into())
        );
        assert_eq!(
            Material::parse("main_hand"),
            Material::Worn("weapon.mainhand")
        );
        assert_eq!(
            Material::parse("placeholder-STONE"),
            Material::Item("minecraft:stone".into())
        );
        assert_eq!(Material::parse("hdb-12"), Material::Foreign("hdb-".into()));
        assert_eq!(Material::parse("AIR"), Material::Nothing);
        assert_eq!(Material::parse("ü"), Material::Item("minecraft:ü".into()));
    }

    #[test]
    fn textures_become_base64() {
        assert_eq!(base64("a"), "YQ==");
        assert_eq!(base64("ab"), "YWI=");
        assert_eq!(base64("abc"), "YWJj");
        assert_eq!(base64(""), "");
        let Material::Skin(value) = Material::parse("texture-ab\"12") else {
            panic!("no skin");
        };
        assert_eq!(value, skin_of_texture("ab12"));
    }

    #[test]
    fn fills_in_name_lore_and_amount() {
        let item = render(
            "material: STONE\ndisplay_name: '&a%player_name%'\nlore:\n  - '&7a\n\n    b'\n  - '{x}'\ndynamic_amount: '%player_level%'\n",
            &[
                ("player_name", "Al\"ex"),
                ("player_level", "12.0"),
                ("{x}", "1\n2"),
            ],
        );
        assert_eq!(item.count, 12);
        assert!(component(&item, "custom_name").contains("Al\\\"ex"));
        assert!(component(&item, "custom_name").contains("\"italic\":false"));
        let lore = Snbt::parse(&item.lore.as_ref().unwrap().1).unwrap();
        let words: Vec<_> = lore.list().iter().map(Snbt::words).collect();
        assert_eq!(words, ["a", "b", "1", "2"]);
    }

    #[test]
    fn every_option_becomes_a_component() {
        let item = render(
            "material: LEATHER_HELMET\nenchantments: ['DAMAGE_ALL;5']\nitem_flags: [HIDE_ENCHANTS]\n\
             hide_attributes: true\nunbreakable: true\nrgb: '255, 0, 1'\nmodel_data: 7\n\
             model_data_component:\n  strings: [a]\n  flags: [true]\n  colors: ['#ff0000']\n\
             damage: 3\nrarity: EPIC\nitem_model: my:hat\ntooltip_style: my:style\n\
             enchantment_glint_override: false\ntrim_material: gold\ntrim_pattern: coast\n\
             nbt_string: 'k:v:w'\nnbt_ints: ['n:5', 'm:x']\ncomponents:\n  max_stack_size: 16\n",
            &[],
        );
        assert!(component(&item, "enchantments").contains("sharpness"));
        assert!(component(&item, "tooltip_display").contains("attribute_modifiers"));
        assert!(component(&item, "custom_model_data").contains('7'));
        assert!(component(&item, "trim").contains("minecraft:coast"));
        assert_eq!(component(&item, "custom_data"), r#"{"k":"v:w","n":5}"#);
        assert_eq!(component(&item, "max_stack_size"), "16");
        for name in [
            "unbreakable",
            "dyed_color",
            "damage",
            "rarity",
            "item_model",
            "tooltip_style",
            "enchantment_glint_override",
        ] {
            component(&item, name);
        }
    }

    #[test]
    fn potions_books_banners_and_stars() {
        let potion = render(
            "material: POTION\npotion_effects: ['JUMP;200;1']\nrgb: '1,2,3'\n",
            &[],
        );
        assert!(component(&potion, "potion_contents").contains("jump_boost"));
        let water = render("material: water_bottle\n", &[]);
        assert!(component(&water, "potion_contents").contains("minecraft:water"));
        let book = render(
            "material: ENCHANTED_BOOK\nenchantments: ['fortune;3']\n",
            &[],
        );
        component(&book, "stored_enchantments");
        let banner = render(
            "material: SHIELD\nbase_color: RED\nbanner_meta: ['BLUE;CIRCLE_MIDDLE']\n",
            &[],
        );
        assert_eq!(component(&banner, "base_color"), "\"red\"");
        assert!(component(&banner, "banner_patterns").contains("minecraft:circle"));
        let star = render("material: FIREWORK_STAR\nrgb: '0,0,255'\n", &[]);
        assert!(component(&star, "firework_explosion").contains("255"));
        let light = render("material: LIGHT\nlight_level: 7\n", &[]);
        assert_eq!(component(&light, "block_state"), "{level:\"7\"}");
    }

    #[test]
    fn worn_items_are_copied() {
        assert!(matches!(
            render("material: main_hand\n", &[]).base,
            Base::Copy(_)
        ));
        assert_eq!(render("material: off_hand\n", &[]).base, Base::Nothing);
    }

    #[test]
    fn mistakes_are_reported() {
        let (_, problems) = look(
            "enchantments: ['x']\npotion_effects: ['a;b;c']\nitem_flags: [NO]\nbanner_meta: [x]\n\
             nbt_string: x\nlore_append_mode: x\ntrim_pattern: coast\namount: x\n",
        );
        assert_eq!(problems.len(), 9, "{problems:?}");
    }

    #[test]
    fn joins_lore() {
        assert_eq!(join("[\"a\"]", "[\"b\",\"c\"]"), "[\"a\",\"b\",\"c\"]");
        assert_eq!(join("[]", "[\"b\"]"), "[\"b\"]");
    }
}
