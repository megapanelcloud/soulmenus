use soulshale_plugin::Profile;

use super::material::{base64, skin_of_texture};
use super::*;
use crate::logic::markup::Mode;
use crate::logic::snbt::Snbt;
use crate::logic::template::testing::Fixed;
use crate::logic::yaml::{self, Node, Problems};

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
fn values_cannot_add_to_snbt() {
    let evil = "x'\"},count:64,components:{a:1";
    for template in [
        "material: STONE\ncomponents:\n  custom_name: \"'%a_b%'\"\n",
        "material: STONE\ncomponents:\n  custom_name: '\"%a_b%\"'\n",
    ] {
        let item = render(template, &[("a_b", evil)]);
        let name = Snbt::parse(&item.components[0].1).unwrap();
        assert_eq!(name.words(), evil);
    }
    // Outside of quotes a value brings no brackets, commas or quotes.
    let item = render(
        "material: STONE\ncomponents:\n  x: '{v:%a_b%}'\n",
        &[("a_b", evil)],
    );
    assert_eq!(item.components[0].1, "{v:xcount:64components:a:1}");
    let item = render(
        "material: 'snbt-{id:\"minecraft:stone\",count:%a_b%}'\n",
        &[("a_b", "1,components:{a:1}")],
    );
    assert_eq!(
        item.base,
        Base::Copy("{id:\"minecraft:stone\",count:1components:a:1}".into())
    );
}
