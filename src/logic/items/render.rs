//! An item as one viewer sees it.

use soulshale_plugin::{Color, CustomModelData, Effect, ItemMeta, Potion, Profile, Rarity, Text};

use super::{Look, LoreMode, Material};
use crate::logic::markup::upright;
use crate::logic::names;
use crate::logic::snbt::quote;
use crate::logic::template::{Template, Values};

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

impl Look {
    /// The material with the values of a viewer.
    fn material(&self, values: &dyn Values) -> Material {
        // A whole stack as SNBT: what values bring must stay values in it.
        let stack = ["snbt-", "placeholder-snbt-"]
            .iter()
            .any(|prefix| self.material.starts_with(prefix));
        Material::parse(&if stack {
            self.material.render_snbt(values)
        } else {
            self.material.render_line(values)
        })
    }

    /// The look for a viewer.
    pub fn render(&self, values: &dyn Values, viewer: &dyn Wearer, straight: bool) -> Rendered {
        let mut meta = ItemMeta::new();
        let material = self.material(values);
        let is_water = material == Material::Water;
        let Some(base) = base_of(material, &mut meta, viewer) else {
            return Rendered::default();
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
            components.push((name.clone(), snbt.render_snbt(values)));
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

/// What the item is made of; `None` for an empty slot. Heads put their profile into `meta`.
fn base_of(material: Material, meta: &mut ItemMeta, viewer: &dyn Wearer) -> Option<Base> {
    let head = |meta: &mut ItemMeta, profile: &Profile| {
        *meta = std::mem::take(meta).profile(profile);
        Base::Item("minecraft:player_head".to_owned())
    };
    Some(match material {
        Material::Nothing => return None,
        Material::Item(id) => Base::Item(id),
        Material::Head(name) => head(meta, &viewer.profile(&name)),
        Material::Skin(value) => head(meta, &Profile::textures(value)),
        Material::Stack(snbt) => Base::Copy(snbt),
        Material::Worn(slot) => Base::Copy(viewer.worn(slot)?),
        Material::Water => Base::Item("minecraft:potion".to_owned()),
        Material::Foreign(_) => Base::Item("minecraft:stone".to_owned()),
    })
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
