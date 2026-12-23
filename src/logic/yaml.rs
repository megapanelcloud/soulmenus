//! Reading menu files: YAML values with the path they stand at, so that a mistake is reported
//! with its place instead of failing the whole menu.

use std::cell::RefCell;

use yaml_rust2::{Yaml, YamlLoader};

/// What is wrong in a file, one line each.
#[derive(Debug, Default)]
pub struct Problems(RefCell<Vec<String>>);

impl Problems {
    pub fn add(&self, path: &str, what: impl std::fmt::Display) {
        self.0.borrow_mut().push(if path.is_empty() {
            what.to_string()
        } else {
            format!("{path}: {what}")
        });
    }

    pub fn into_list(self) -> Vec<String> {
        self.0.into_inner()
    }
}

/// Parses a file whose top level holds keys.
pub fn parse(text: &str) -> Result<Yaml, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let documents = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
    match documents.into_iter().next() {
        Some(root @ Yaml::Hash(_)) => Ok(root),
        Some(_) => Err("the file has no keys at its top level".to_owned()),
        None => Err("the file is empty".to_owned()),
    }
}

/// A value of a file and where it stands.
#[derive(Clone, Debug)]
pub struct Node<'y> {
    yaml: &'y Yaml,
    pub path: String,
    problems: &'y Problems,
}

/// The text of a value that is no list and no section.
fn scalar(yaml: &Yaml) -> Option<String> {
    match yaml {
        Yaml::String(text) | Yaml::Real(text) => Some(text.clone()),
        Yaml::Integer(n) => Some(n.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

impl<'y> Node<'y> {
    pub fn root(yaml: &'y Yaml, problems: &'y Problems) -> Node<'y> {
        Node {
            yaml,
            path: String::new(),
            problems,
        }
    }

    /// Reports a mistake at this place.
    pub fn problem(&self, what: impl std::fmt::Display) {
        self.problems.add(&self.path, what);
    }

    fn child(&self, name: &str, yaml: &'y Yaml) -> Node<'y> {
        let path = if self.path.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.path)
        };
        Node {
            yaml,
            path,
            problems: self.problems,
        }
    }

    /// The value of a key; `None` when it is missing or empty.
    pub fn get(&self, key: &str) -> Option<Node<'y>> {
        let yaml = self
            .yaml
            .as_hash()?
            .iter()
            .find(|(k, _)| scalar(k).is_some_and(|k| k == key))?
            .1;
        (!matches!(yaml, Yaml::Null | Yaml::BadValue)).then(|| self.child(key, yaml))
    }

    /// The keys and values of a section, in the order of the file.
    pub fn entries(&self) -> Vec<(String, Node<'y>)> {
        let Some(section) = self.yaml.as_hash() else {
            self.problem("a section with keys is expected");
            return Vec::new();
        };
        section
            .iter()
            .filter_map(|(key, value)| {
                let key = scalar(key)?;
                let child = self.child(&key, value);
                Some((key, child))
            })
            .collect()
    }

    pub fn is_section(&self) -> bool {
        matches!(self.yaml, Yaml::Hash(_))
    }

    /// A single value as text.
    pub fn text(&self) -> Option<String> {
        let text = scalar(self.yaml);
        if text.is_none() {
            self.problem("a single value is expected");
        }
        text
    }

    /// Whether it has neither a value nor keys.
    pub fn is_blank(&self) -> bool {
        match self.yaml {
            Yaml::Null => true,
            Yaml::Hash(keys) => keys.is_empty(),
            _ => false,
        }
    }

    /// As [`texts`](Self::texts), and `None` when an entry is no text.
    pub fn all_texts(&self) -> Option<Vec<String>> {
        let expected = match self.yaml {
            Yaml::Array(items) => items.len(),
            _ => 1,
        };
        Some(self.texts()).filter(|texts| texts.len() == expected)
    }

    /// A list of values, or a single one.
    pub fn texts(&self) -> Vec<String> {
        match self.yaml {
            Yaml::Array(items) => items
                .iter()
                .filter_map(|item| {
                    match item {
                        Yaml::Null => Some(String::new()),
                        // `- [close]` without quotes is a list in YAML.
                        Yaml::Array(inner) => match inner.as_slice() {
                            [one] => scalar(one).map(|s| format!("[{s}]")),
                            _ => None,
                        },
                        item => scalar(item),
                    }
                    .or_else(|| {
                        self.problem("an entry of the list is no text; put quotes around it");
                        None
                    })
                })
                .collect(),
            _ => self.text().into_iter().collect(),
        }
    }

    pub fn bool(&self) -> Option<bool> {
        let text = self.text()?;
        match text.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" => Some(true),
            "false" | "no" | "off" => Some(false),
            _ => {
                self.problem(format_args!("`{text}` is not true or false"));
                None
            }
        }
    }

    pub fn number<T: std::str::FromStr>(&self) -> Option<T> {
        let text = self.text()?;
        let number = text.trim().parse().ok();
        if number.is_none() {
            self.problem(format_args!("`{text}` is no valid number here"));
        }
        number
    }

    pub fn text_of(&self, key: &str) -> Option<String> {
        self.get(key)?.text()
    }

    pub fn bool_of(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|n| n.bool()).unwrap_or(default)
    }

    /// Reports keys nobody reads, which are mostly typos.
    pub fn only(&self, known: &[&str]) {
        if let Some(section) = self.yaml.as_hash() {
            for key in section.keys().filter_map(scalar) {
                if !known.contains(&key.as_str()) {
                    self.problem(format_args!("the key `{key}` is unknown and has no effect"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_in_the_order_of_the_file() {
        let yaml = parse("b: 1\na: [x, 2, true]\n3: yes\nn:\n").unwrap();
        let problems = Problems::default();
        let root = Node::root(&yaml, &problems);
        let keys: Vec<_> = root.entries().into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["b", "a", "3", "n"]);
        assert_eq!(root.get("a").unwrap().texts(), ["x", "2", "true"]);
        assert_eq!(root.get("b").unwrap().texts(), ["1"]);
        assert!(root.bool_of("3", false));
        assert!(root.get("n").is_none());
        assert!(problems.into_list().is_empty());
    }

    #[test]
    fn unquoted_actions_are_read() {
        let yaml = parse("c:\n  - [close]\n  - '[refresh]'\n").unwrap();
        let problems = Problems::default();
        let list = Node::root(&yaml, &problems).get("c").unwrap().texts();
        assert_eq!(list, ["[close]", "[refresh]"]);
    }

    #[test]
    fn mistakes_name_their_place() {
        let yaml = parse("items:\n  a:\n    slot: x\n    oops: 1\n").unwrap();
        let problems = Problems::default();
        let item = Node::root(&yaml, &problems)
            .get("items")
            .unwrap()
            .get("a")
            .unwrap();
        assert_eq!(item.get("slot").unwrap().number::<u32>(), None);
        item.only(&["slot"]);
        let list = problems.into_list();
        assert!(list[0].starts_with("items.a.slot: `x`"), "{list:?}");
        assert!(list[1].starts_with("items.a: the key `oops`"), "{list:?}");
    }

    #[test]
    fn broken_files_are_errors() {
        assert!(parse("").is_err());
        assert!(parse("- a").is_err());
        assert!(parse("a: 'x").is_err());
        assert!(parse("\u{feff}a: 1").is_ok());
    }
}
