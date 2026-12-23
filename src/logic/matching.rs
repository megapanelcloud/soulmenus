//! How the names, lore and model data of an item compare for `has item`.

use crate::logic::items::parse_color;
use crate::logic::numbers::parse_number;
use crate::logic::requirement::{Compare, ItemTest, compare};
use crate::logic::snbt::Snbt;

pub(crate) fn fits(has: &str, wanted: &str, contains: bool, ignore_case: bool) -> bool {
    let how = if contains {
        Compare::Contains
    } else {
        Compare::Equals
    };
    compare(how, ignore_case, has, wanted)
}

/// With `lore_contains` every wanted line must be part of some line, else all lines must be
/// the same.
pub(crate) fn lore_fits(has: &[String], wanted: &[String], test: &ItemTest) -> bool {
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
pub(crate) fn same_values(list: &str, has: &[Snbt], wanted: &[String]) -> bool {
    has.len() >= wanted.len()
        && has.iter().zip(wanted).all(|(has, wanted)| match list {
            "strings" => has.text() == Some(wanted),
            "flags" => has.number() == Some(f64::from(u8::from(wanted == "true"))),
            "colors" => parse_color(wanted).map(|c| f64::from(c.value())) == has.number(),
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
