use std::path::PathBuf;

use super::*;
use crate::storage::{EXAMPLES, write_examples};

/// A folder that is removed at the end of a test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("soulmenus-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MENU: &str = "open_command: go\nitems:\n  a: {material: STONE, slot: 0}\n";

#[test]
fn the_examples_have_no_mistakes() {
    let folder = Folder::new("examples");
    write_examples(&folder.0).unwrap();
    let (menus, report) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(menus.len(), EXAMPLES.len());
}

#[test]
fn existing_folders_stay_as_they_are() {
    let folder = Folder::new("existing");
    folder.write("own.yml", MENU);
    write_examples(&folder.0).unwrap();
    let (menus, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    assert_eq!(menus.keys().collect::<Vec<_>>(), ["own"]);
}

#[test]
fn folders_doubles_and_shared_commands() {
    let folder = Folder::new("doubles");
    folder.write("A.yml", MENU);
    folder.write("more/a.yml", MENU);
    folder.write("more/b.YAML", MENU);
    folder.write("readme.txt", "x");
    let (menus, report) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    assert_eq!(menus.keys().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(menus["a"].name, "A");
    assert_eq!(report.problems.len(), 2, "{:?}", report.problems);
}

#[test]
fn a_broken_file_keeps_its_menu() {
    let folder = Folder::new("broken");
    folder.write("a.yml", MENU);
    let (old, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    folder.write("a.yml", "items: [");
    let (menus, report) = read_menus(&folder.0, Mode::Auto, &old);
    assert!(Arc::ptr_eq(&menus["a"], &old["a"]));
    assert_eq!(report.problems.len(), 2);
    let (menus, _) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    assert!(menus.is_empty());
}

#[test]
fn a_shared_command_is_reported_for_the_menu_it_does_not_open() {
    let folder = Folder::new("shared");
    folder.write("b.yml", MENU);
    folder.write("more/a.yml", MENU);
    let (_, report) = read_menus(&folder.0, Mode::Auto, &Menus::new());
    assert_eq!(report.problems, ["b.yml: /go opens the menu `a` already"]);
}
