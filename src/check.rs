//! Answers requirements for a player.

use std::sync::Arc;

use soulshale_plugin::abi::inventories::{Holder, holder};
use soulshale_plugin::services::Economy;
use soulshale_plugin::{Ctx, ItemStack, Player, Uuid, World, abi, raw};

use crate::cooldown;
use crate::item::{self, Material};
use crate::meta;
use crate::requirement::{ItemTest, Object, Requirements, Test, compare};
use crate::run::run;
use crate::snbt::Snbt;
use crate::state::{Core, Session, id};
use crate::template::{Template, Values};
use crate::viewer::Viewer;

/// The main inventory; armour and the off hand follow.
const MAIN: usize = 36;
const OFF_HAND: usize = 40;
const SLOTS: usize = 41;

/// Whether the player meets the requirements. Runs their commands.
pub fn met(
    core: &Arc<Core>,
    ctx: &Ctx<'_>,
    session: &Arc<Session>,
    requirements: &Requirements,
    depth: u8,
) -> bool {
    let viewer = Viewer::of(session);
    let met = requirements.met(
        |test| {
            let answer = answer(core, ctx, session, &viewer, test);
            core.debug(|| format!("{}: {test:?}: {answer:?}", session.player_name));
            answer
        },
        |commands| run(core, ctx, session, commands, depth),
    );
    if !met {
        run(core, ctx, session, &requirements.deny, depth);
    }
    met
}

/// Whether a check is met; `None` when it cannot be answered, which counts as not met.
fn answer(
    core: &Core,
    ctx: &Ctx<'_>,
    session: &Session,
    viewer: &Viewer<'_>,
    test: &Test,
) -> Option<bool> {
    let player = session.player;
    let online = Player::new(player);
    let number = |t: &Template| {
        let text = t.render(viewer);
        let number = parse_number(&text);
        if number.is_none() {
            core.debug(|| format!("`{text}` is no number"));
        }
        number
    };
    let has = |node: &Template| online.has_permission(node.render(viewer).trim()).ok();
    Some(match test {
        Test::Permission(node) => has(node)?,
        Test::Permissions { nodes, minimum } => {
            let mut count = 0;
            for node in nodes {
                count += usize::from(has(node)?);
            }
            count >= *minimum
        }
        Test::Money(amount) => {
            let amount = number(amount)?;
            match Economy::balance(player, "") {
                Ok(balance) => balance >= amount,
                Err(e) => {
                    if core.first_time("money") {
                        soulshale_plugin::warn!(
                            "a menu asks for money, but there is no economy plugin that answers: {e}"
                        );
                    }
                    return None;
                }
            }
        }
        Test::Exp { amount, levels } => {
            let amount = number(amount)?;
            let me = ctx.player(player);
            let level = me.xp_level().ok()?;
            let have = if *levels {
                level
            } else {
                crate::exp::total(level, me.xp_progress().ok()?)
            };
            #[allow(clippy::cast_precision_loss)]
            let have = have as f64;
            have >= amount
        }
        Test::Item(wanted) => has_item(ctx, player, viewer, wanted)?,
        Test::Meta { key, kind, value } => {
            let key = meta::key(&key.render(viewer))?;
            let have = meta::read(&ctx.player(player).entity(), &key).ok()?;
            have.is_some_and(|v| v.kind() == *kind && v.meets(&value.render(viewer)))
        }
        Test::Near {
            world,
            at: [x, y, z],
            distance,
        } => {
            let at = online.position().ok()?;
            let world = World::find(world.render(viewer).trim()).ok()?;
            let (dx, dy, dz) = (
                at.pos.x - number(x)?,
                at.pos.y - number(y)?,
                at.pos.z - number(z)?,
            );
            let distance = number(distance)?;
            world == World(at.world) && dx * dx + dy * dy + dz * dz <= distance * distance
        }
        Test::Cooldown(name) => {
            let left =
                core.cooldowns
                    .remaining(id(player), name.render(viewer).trim(), cooldown::now());
            left > 0
        }
        Test::Expression(expression) => expression.eval(viewer).truthy(),
        Test::Text {
            input,
            output,
            how,
            ignore_case,
        } => compare(
            *how,
            *ignore_case,
            &input.render(viewer),
            &output.render(viewer),
        ),
        Test::Number { input, output, how } => how.holds(number(input)?, number(output)?),
        // A regex that takes too long is given up and not met.
        Test::Matches { input, regex } => regex.is_match(&input.render(viewer)).ok()?,
        Test::Length { input, min, max } => {
            let length = input.render(viewer).chars().count();
            length >= *min && max.is_none_or(|max| length <= max)
        }
        Test::Object { input, object } => is_object(&input.render(viewer), *object),
    })
}

/// A number as placeholders write it, also with commas between the thousands.
pub fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    text.parse()
        .ok()
        .or_else(|| {
            let (whole, _) = text.split_once('.').unwrap_or((text, ""));
            let mut groups = whole.trim_start_matches(['-', '+']).split(',');
            let first = groups.next()?;
            let grouped = (1..=3).contains(&first.len())
                && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
            grouped.then(|| text.replace(',', "").parse().ok())?
        })
        .filter(|n: &f64| n.is_finite())
}

fn is_object(text: &str, object: Object) -> bool {
    let text = text.trim();
    match object {
        Object::Int => text.parse::<i32>().is_ok(),
        Object::Double => text.parse::<f64>().is_ok_and(f64::is_finite),
        Object::Player => Player::find(text).is_ok(),
        Object::Uuid => is_uuid(text),
    }
}

fn is_uuid(text: &str) -> bool {
    let lengths: Vec<usize> = text.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
}

/// The slots of a player's inventory.
pub fn inventory(ctx: &Ctx<'_>, player: Uuid) -> Option<Vec<ItemStack>> {
    let mut slots = [abi::item_stack::EMPTY; SLOTS];
    raw::inventories::slots(ctx, &holder_of(player), 0, &mut slots).ok()?;
    Some(slots.into_iter().map(ItemStack::from_handle).collect())
}

/// A player's inventory for calls on slots.
pub fn holder_of(player: Uuid) -> Holder {
    Holder {
        size: abi::size_of::<Holder>(),
        kind: holder::ENTITY,
        entity: player,
        pos: abi::BlockPos { x: 0, y: 0, z: 0 },
        world: abi::WorldHandle::NONE,
        container: 0,
    }
}

fn has_item(ctx: &Ctx<'_>, player: Uuid, viewer: &Viewer<'_>, wanted: &ItemTest) -> Option<bool> {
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

fn fits(has: &str, wanted: &str, contains: bool, ignore_case: bool) -> bool {
    let how = if contains {
        crate::requirement::Compare::Contains
    } else {
        crate::requirement::Compare::Equals
    };
    compare(how, ignore_case, has, wanted)
}

/// With `lore_contains` every wanted line must be part of some line, else all lines must be
/// the same.
fn lore_fits(has: &[String], wanted: &[String], test: &ItemTest) -> bool {
    if test.lore_contains {
        wanted
            .iter()
            .all(|w| has.iter().any(|h| fits(h, w, true, test.lore_ignore_case)))
    } else {
        has.len() == wanted.len()
            && has
                .iter()
                .zip(wanted)
                .all(|(h, w)| fits(h, w, false, test.lore_ignore_case))
    }
}

/// Whether a list of custom model data has the wanted values at the same places.
fn same_values(list: &str, has: &[Snbt], wanted: &[String]) -> bool {
    has.len() >= wanted.len()
        && has.iter().zip(wanted).all(|(has, wanted)| match list {
            "strings" => has.text() == Some(wanted),
            "flags" => has.number() == Some(f64::from(u8::from(wanted == "true"))),
            "colors" => item::parse_color(wanted).map(|c| f64::from(c.value())) == has.number(),
            // The server keeps them as 32-bit floats.
            _ => parse_number(wanted)
                .zip(has.number())
                .is_some_and(|(w, h)| (w - h).abs() < 1e-4 * w.abs().max(1.0)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_placeholders_write_them() {
        for (text, number) in [
            ("5", Some(5.0)),
            (" 1,234,567.5 ", Some(1_234_567.5)),
            ("-1,000", Some(-1000.0)),
            ("1,5", None),
            ("1,2345", None),
            ("", None),
            ("nan", None),
            ("%x_y%", None),
        ] {
            assert_eq!(parse_number(text), number, "{text}");
        }
    }

    #[test]
    fn objects() {
        assert!(is_object("5", Object::Int) && !is_object("5.5", Object::Int));
        assert!(is_object("5.5", Object::Double) && !is_object("x", Object::Double));
        assert!(is_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        assert!(!is_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf"));
        assert!(!is_uuid("zzzzzzzz-44e9-4726-a5be-fca90e38aaf5"));
    }

    #[test]
    fn lore_matches_whole_or_in_part() {
        let lines = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let has = lines(&["First line", "Second"]);
        let mut test = ItemTest::default();
        assert!(lore_fits(&has, &lines(&["First line", "Second"]), &test));
        assert!(!lore_fits(&has, &lines(&["First line"]), &test));
        test.lore_contains = true;
        assert!(lore_fits(&has, &lines(&["Second", "irst"]), &test));
        assert!(!lore_fits(&has, &lines(&["second"]), &test));
        test.lore_ignore_case = true;
        assert!(lore_fits(&has, &lines(&["second"]), &test));
    }

    #[test]
    fn model_data_values() {
        let data =
            Snbt::parse("{floats:[7.0f,0.1f],flags:[1b],strings:[\"a\"],colors:[255]}").unwrap();
        let has = |list: &str, wanted: &[&str]| {
            let wanted: Vec<String> = wanted.iter().map(|s| (*s).to_owned()).collect();
            same_values(list, data.get(list).unwrap().list(), &wanted)
        };
        assert!(has("floats", &["7"]) && has("floats", &["7", "0.1"]));
        assert!(!has("floats", &["8"]) && !has("floats", &["7", "0.1", "1"]));
        assert!(has("flags", &["true"]) && !has("flags", &["false"]));
        assert!(has("strings", &["a"]) && has("colors", &["0, 0, 255"]));
    }
}
