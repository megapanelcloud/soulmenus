use super::*;
use crate::logic::markup::Mode;
use crate::logic::yaml::Node;
use crate::logic::yaml::{self, Problems};

fn read(text: &str) -> (Requirements, Vec<String>) {
    let file = yaml::parse(text).unwrap();
    let problems = Problems::default();
    let list = Requirements::read(&Node::root(&file, &problems), Mode::Auto);
    (list, problems.into_list())
}

/// Checks named by their permission: `yes` is met, `no` is not, `?` cannot be answered.
fn met(text: &str) -> (bool, usize) {
    let (list, problems) = read(text);
    assert_eq!(problems, Vec::<String>::new());
    let mut ran = 0;
    let met = list.met(
        |test| match test {
            Test::Permission(node) => match node.as_static() {
                Some("yes") => Some(true),
                Some("no") => Some(false),
                _ => None,
            },
            _ => panic!("{test:?}"),
        },
        |actions| ran += actions.len(),
    );
    (met, ran)
}

fn list(checks: &[(&str, &str)], more: &str) -> String {
    let mut out = String::from("requirements:\n");
    for (i, (kind, node)) in checks.iter().enumerate() {
        out.push_str(&format!(
            "  r{i}:\n    type: '{kind}'\n    permission: '{node}'\n    \
             success_commands: ['[close]']\n    deny_commands: ['[close]', '[close]']\n"
        ));
        if node.is_empty() {
            panic!("no node");
        }
    }
    out + more
}

#[test]
fn all_must_be_met() {
    assert_eq!(
        met(&list(&[("perm", "yes"), ("!perm", "no")], "")),
        (true, 2)
    );
    // The first that is not met ends it.
    assert_eq!(
        met(&list(&[("perm", "no"), ("perm", "yes")], "")),
        (false, 2)
    );
}

#[test]
fn unanswerable_checks_are_never_met() {
    assert!(!met(&list(&[("perm", "?")], "")).0);
    assert!(!met(&list(&[("!perm", "?")], "")).0);
}

#[test]
fn a_minimum_of_optional_ones() {
    let checks = list(&[("perm", "no"), ("perm", "yes"), ("perm", "yes")], "")
        .replace("    success", "    optional: true\n    success");
    assert!(met(&checks).0);
    assert!(met(&format!("{checks}minimum_requirements: 2\n")).0);
    assert!(!met(&format!("{checks}minimum_requirements: 3\n")).0);
    // Two denied commands, one success, then it stops.
    let stop = format!("{checks}minimum_requirements: 1\nstop_at_success: true\n");
    assert_eq!(met(&stop), (true, 3));
}

#[test]
fn every_type_is_read() {
    let (list, problems) = read(
        "requirements:\n\
         \x20 a: {type: has permissions, permissions: [a, b], minimum: 1}\n\
         \x20 b: {type: has money, amount: 5}\n\
         \x20 c: {type: '!has money', placeholder: '%a_b%'}\n\
         \x20 d: {type: has exp, amount: 5, level: true}\n\
         \x20 e: {type: has item, material: STONE, amount: 2, name: x, lore: [a], strict: true}\n\
         \x20 f: {type: has meta, key: k, meta_type: integer, value: 5}\n\
         \x20 g: {type: is near, location: 'world, 1, 2, 3', distance: 5}\n\
         \x20 h: {type: '!has ephemeral cooldown', id: daily}\n\
         \x20 i: {type: javascript, expression: '1 < 2'}\n\
         \x20 j: {type: string equals ignorecase, input: a, output: A}\n\
         \x20 k: {type: '!string contains', input: a, output: b}\n\
         \x20 l: {type: '>=', input: 1, output: 0}\n\
         \x20 m: {type: '!=', input: 1, output: 0}\n\
         \x20 n: {type: regex matches, input: a, regex: '^(?!b)'}\n\
         \x20 o: {type: string length, input: a, min: 1}\n\
         \x20 p: {type: is object, input: 5, object: int}\n\
         \x20 q: {type: does not have item, material: AIR}\n",
    );
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(list.checks.len(), 17);
    let negated: Vec<usize> = (0..17).filter(|i| list.checks[*i].negate).collect();
    assert_eq!(negated, [2, 7, 10, 16]);
    assert!(matches!(
        list.checks[12].test,
        Test::Number {
            how: Order::NotEqual,
            ..
        }
    ));
}

#[test]
fn broken_ones_never_let_anybody_through() {
    let (list, problems) = read(
        "requirements:\n\
         \x20 a: {type: has permisson, permission: x}\n\
         \x20 b: {type: has permission}\n\
         \x20 c: {type: javascript, expression: '1 <'}\n\
         \x20 d: {type: regex, input: a, regex: '('}\n\
         \x20 e: {permission: x}\n\
         \x20 f: 5\n",
    );
    assert_eq!(problems.len(), 6, "{problems:?}");
    assert_eq!(list.checks.len(), 6);
    for check in &list.checks {
        assert!(matches!(check.test, Test::Never) && !check.negate && !check.optional);
    }
}

#[test]
fn texts_and_numbers_compare() {
    assert!(compare(Compare::Equals, true, "ÄB", "äb"));
    assert!(!compare(Compare::Equals, false, "AB", "ab"));
    assert!(compare(Compare::Contains, false, "abc", "bc"));
    assert!(Order::LessEqual.holds(1.0, 1.0));
    assert!(!Order::Equal.holds(f64::NAN, f64::NAN));
}

#[test]
fn a_list_that_cannot_be_read_is_never_met() {
    for text in [
        "requirement: {a: {type: perm, permission: x}}",
        "requirements: [a]",
        "minimum_requirements: abc\nstop_at_success: true\nrequirements: {a: {type: perm, permission: x, optional: true}}",
        "requirements: {a: {type: string length, input: x, min: abc}}",
    ] {
        let yaml = crate::logic::yaml::parse(text).unwrap();
        let problems = crate::logic::yaml::Problems::default();
        let list = Requirements::read(&Node::root(&yaml, &problems), Mode::Auto);
        assert!(!list.met(|_| Some(true), |_| {}), "{text}");
        assert!(!problems.into_list().is_empty(), "{text}");
    }
}
