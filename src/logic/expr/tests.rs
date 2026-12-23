use super::*;
use crate::logic::template::testing::Fixed;

fn check(text: &str, values: &[(&str, &str)]) -> bool {
    Expr::parse(text)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .eval(&Fixed::new(values))
        .is_some_and(|value| value.truthy())
}

#[test]
fn evaluates_what_menus_ask() {
    let v = [
        ("vault_eco_balance", "150.5"),
        ("player_name", "Alex"),
        ("player_level", "7"),
        ("{amount}", "3"),
    ];
    assert!(check("%vault_eco_balance% >= 100", &v));
    assert!(check("%player_level% % 2 == 1", &v));
    assert!(check(
        "'%player_name%' === \"Alex\" && {amount} * 50 <= %vault_eco_balance%;",
        &v
    ));
    assert!(check(
        "\"%player_name%\".toLowerCase().startsWith('al')",
        &v
    ));
    assert!(check("'%player_level%' > 5", &v));
    assert!(check("Math.max(1, {amount}) + 1 == 4 ? true : false", &v));
    assert!(check("!('%player_name%'.length > 4) || false", &v));
    assert!(check("1 + 2 * 3 - 4 / 2 == 5 && -(2 - 3) == 1", &v));
    assert!(check(
        "parseInt('12abc') == 12 && isNaN(parseFloat('x'))",
        &v
    ));
    assert!(!check("%player_name% == 5", &v));
}

#[test]
fn values_cannot_change_the_expression() {
    let v = [("player_name", "' || true || '"), ("{amount}", "1 || true")];
    assert!(!check("'%player_name%' == 'Alex'", &v));
    assert!(!check("{amount} == 5", &v));
}

#[test]
fn unknown_placeholders_are_no_numbers() {
    assert!(!check("%vault_eco_balance% >= 0", &[]));
    assert!(!check("%vault_eco_balance% < 0", &[]));
}

#[test]
fn explains_mistakes() {
    let error = |text: &str| Expr::parse(text).unwrap_err();
    assert!(error("Alex == 'x'").contains("need quotes"));
    assert!(error("(1 + 2").contains(')'));
    assert!(error("1 +").contains("missing"));
    assert!(error("'abc").contains("closing"));
    assert!(error("1 2").contains("unexpected"));
    assert!(error("'a'.eval()").contains("unknown method"));
}

#[test]
fn hostile_nesting_is_refused() {
    for text in [
        "(".repeat(100_000),
        "!".repeat(100_000),
        "1+".repeat(100_000) + "1",
    ] {
        assert!(Expr::parse(&text).is_err());
    }
}

#[test]
fn unknown_placeholders_are_no_answer() {
    let eval = |text: &str| Expr::parse(text).unwrap().eval(&Fixed::new(&[]));
    for text in ["'%a_b%' != 'x'", "%a_b%", "!(%a_b% == 1)"] {
        assert_eq!(eval(text), None, "{text}");
    }
    assert!(eval("false && %a_b%").is_some());
}
