//! The forms a `material` can have.

use crate::logic::names;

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
pub(crate) fn skin_of_texture(id: &str) -> String {
    let id: String = id.chars().filter(char::is_ascii_hexdigit).collect();
    base64(&format!(
        r#"{{"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/{id}"}}}}}}"#
    ))
}

pub(crate) fn base64(text: &str) -> String {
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
