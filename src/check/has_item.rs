//! `has item`: what a player carries.

use soulshale_plugin::{Ctx, ItemStack, Uuid};

use super::inventory::{MAIN, OFF_HAND, inventory};
use crate::logic::items::Material;
use crate::logic::matching::{fits, lore_fits, same_values};
use crate::logic::numbers::parse_number;
use crate::logic::requirement::ItemTest;
use crate::logic::snbt::Snbt;
use crate::logic::template::{Template, Values};
use crate::menus::viewer::Viewer;

pub(crate) fn has_item(
    ctx: &Ctx<'_>,
    player: Uuid,
    viewer: &Viewer<'_>,
    wanted: &ItemTest,
) -> Option<bool> {
    let stacks = inventory(ctx, player)?;
    let wanted = Wanted::of(wanted, viewer)?;
    let mut count = 0;
    for (slot, stack) in stacks.iter().enumerate() {
        let searched = match slot {
            0..MAIN => true,
            OFF_HAND => wanted.test.offhand,
            _ => wanted.test.armor,
        };
        if !searched {
            continue;
        }
        let held = stack.count().ok()?;
        if held == 0 {
            // AIR asks for a free slot.
            if wanted.nothing {
                return Some(true);
            }
        } else if !wanted.nothing && wanted.matches(stack) {
            count += u64::from(held);
            if count >= wanted.amount {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// What is asked for, filled in for the viewer.
struct Wanted<'t> {
    test: &'t ItemTest,
    nothing: bool,
    material: Option<String>,
    amount: u64,
    damage: Option<String>,
    name: Option<String>,
    lore: Vec<String>,
    /// The `custom_model_data` lists: name and values.
    model: Vec<(&'static str, Vec<String>)>,
}

impl<'t> Wanted<'t> {
    fn of(test: &'t ItemTest, viewer: &dyn Values) -> Option<Wanted<'t>> {
        let render = |t: &Template| t.render(viewer).trim().to_owned();
        let (nothing, material) = match &test.material {
            Some(material) => match Material::parse(&material.render(viewer)) {
                Material::Nothing => (true, None),
                Material::Item(id) => (false, Some(id)),
                Material::Head(_) | Material::Skin(_) => {
                    (false, Some("minecraft:player_head".to_owned()))
                }
                Material::Water => (false, Some("minecraft:potion".to_owned())),
                _ => return None,
            },
            None => (false, None),
        };
        let texts = |list: &[Template]| list.iter().map(render).collect::<Vec<_>>();
        let mut floats = texts(&test.model.floats);
        floats.extend(test.model_data.as_ref().map(render));
        let model = [
            ("floats", floats),
            ("flags", texts(&test.model.flags)),
            ("strings", texts(&test.model.strings)),
            ("colors", texts(&test.model.colors)),
        ];
        Some(Wanted {
            test,
            nothing,
            material,
            amount: match &test.amount {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Some(amount) => (parse_number(&amount.render(viewer))?.ceil() as u64).max(1),
                None => 1,
            },
            damage: test.damage.as_ref().map(render),
            name: test.name.as_ref().map(|n| n.words(viewer)),
            lore: test.lore.iter().map(|l| l.words(viewer)).collect(),
            model: model.into_iter().filter(|(_, v)| !v.is_empty()).collect(),
        })
    }

    fn matches(&self, stack: &ItemStack) -> bool {
        let component = |name: &str| {
            let snbt = stack.component(name).ok()?;
            Snbt::parse(&snbt)
        };
        if let Some(material) = &self.material
            && !stack
                .kind()
                .is_ok_and(|k| k.name().is_ok_and(|n| n == *material))
        {
            return false;
        }
        let has = |name: &str| stack.component(name).is_ok();
        if self.test.strict
            && ((self.name.is_none() && has("minecraft:custom_name"))
                || (self.model.is_empty() && has("minecraft:custom_model_data"))
                || (self.lore.is_empty()
                    && component("minecraft:lore").is_some_and(|l| !l.list().is_empty())))
        {
            return false;
        }
        if let Some(damage) = &self.damage {
            let has = component("minecraft:damage").and_then(|d| d.number());
            if parse_number(damage) != Some(has.unwrap_or(0.0)) {
                return false;
            }
        }
        if !self.model.is_empty() {
            let has = component("minecraft:custom_model_data");
            let same = self.model.iter().all(|(list, values)| {
                let has = has.as_ref().and_then(|d| d.get(list));
                same_values(list, has.map_or(&[], Snbt::list), values)
            });
            if !same {
                return false;
            }
        }
        if let Some(name) = &self.name {
            let has = component("minecraft:custom_name").map(|n| n.words());
            if !has.is_some_and(|has| {
                fits(
                    &has,
                    name,
                    self.test.name_contains,
                    self.test.name_ignore_case,
                )
            }) {
                return false;
            }
        }
        if !self.lore.is_empty() {
            let has: Vec<String> = component("minecraft:lore")
                .map(|l| l.list().iter().map(Snbt::words).collect())
                .unwrap_or_default();
            if !lore_fits(&has, &self.lore, self.test) {
                return false;
            }
        }
        true
    }
}
