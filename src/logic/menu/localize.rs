//! Menus in more than one language. A text or a list of commands may have twins for other
//! languages, such as `lore_de` next to `lore`: who plays in that language gets the twin.

use std::collections::BTreeSet;

use yaml_rust2::Yaml;
use yaml_rust2::yaml::Hash;

/// The keys that can have a twin; so can every key ending in `commands`.
const TEXTS: [&str; 4] = ["menu_title", "display_name", "lore", "args_usage_message"];

/// The key a twin stands in for, and its language: `lore_de` is `lore` in `de`.
fn twin(key: &str) -> Option<(&str, &str)> {
    let (base, language) = key.rsplit_once('_')?;
    let localizable = TEXTS.contains(&base) || base.ends_with("commands");
    let code = language.len() == 2 && language.bytes().all(|b| b.is_ascii_lowercase());
    (localizable && code).then_some((base, language))
}

/// The languages a file has twins for.
pub fn languages(yaml: &Yaml) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    collect(yaml, &mut found);
    found
}

fn collect(yaml: &Yaml, found: &mut BTreeSet<String>) {
    match yaml {
        Yaml::Hash(entries) => {
            for (key, value) in entries {
                if let Some((_, language)) = key.as_str().and_then(twin) {
                    found.insert(language.to_owned());
                }
                collect(value, found);
            }
        }
        Yaml::Array(entries) => entries.iter().for_each(|e| collect(e, found)),
        _ => {}
    }
}

/// The file as readers of a language see it: their twins stand in for the keys they belong
/// to, all twins are gone. `None` is the file without any.
pub fn localize(yaml: &Yaml, language: Option<&str>) -> Yaml {
    match yaml {
        Yaml::Hash(entries) => {
            let mut out = Hash::new();
            for (key, value) in entries {
                if key.as_str().and_then(twin).is_none() {
                    out.insert(key.clone(), localize(value, language));
                }
            }
            for (key, value) in entries {
                if let Some((base, of)) = key.as_str().and_then(twin)
                    && Some(of) == language
                {
                    out.insert(Yaml::String(base.to_owned()), localize(value, language));
                }
            }
            Yaml::Hash(out)
        }
        Yaml::Array(entries) => {
            Yaml::Array(entries.iter().map(|e| localize(e, language)).collect())
        }
        other => other.clone(),
    }
}
