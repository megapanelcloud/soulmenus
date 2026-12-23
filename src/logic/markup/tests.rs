use super::codes::codes_to_tags;
use super::*;
use crate::logic::template::testing::Fixed;

fn json(text: &str, values: &[(&str, &str)]) -> String {
    Markup::parse(text, Mode::Auto)
        .text(&Fixed::new(values))
        .as_str()
        .to_owned()
}

#[test]
fn tells_the_two_formats_apart() {
    assert_eq!(json("&6Gold", &[]), json("<gold>Gold", &[]));
    assert_eq!(json("&#ff8800x", &[]), json("<#ff8800>x", &[]));
    // Not a tag: stays legacy text.
    assert!(!Markup::parse("&a<3 <you>", Mode::Auto).mini);
    assert!(Markup::parse("<click:open_url:'https://a.b'>x", Mode::Auto).mini);
    assert!(!Markup::parse("<gold>x", Mode::Legacy).mini);
}

#[test]
fn codes_work_next_to_tags() {
    assert_eq!(
        codes_to_tags("&lBold &aGreen&r <gold>x"),
        "<b>Bold </b><green>Green<reset> <gold>x"
    );
    assert_eq!(codes_to_tags("&x&f&f&8&8&0&0x"), "<#ff8800>x");
    let link = "<click:open_url:'https://a.b/?a=1&b=2'>&bx";
    assert_eq!(
        codes_to_tags(link),
        "<click:open_url:'https://a.b/?a=1&b=2'><aqua>x"
    );
    assert_eq!(codes_to_tags("Tom & Jerry &"), "Tom & Jerry &");
}

#[test]
fn values_format_but_do_nothing_else() {
    let name = [("player_name", "<red>A<click:run_command:/op me>B</click>")];
    let shown = json("<gold>%player_name%", &name);
    assert!(shown.contains("\"red\""), "{shown}");
    assert!(!shown.contains("click_event"), "{shown}");
    assert!(shown.contains("<click:run_command:/op me>"), "{shown}");
    // The template's own click stays.
    let own = json("<click:run_command:/spawn>%player_name%</click>", &name);
    assert_eq!(own.matches("click_event").count(), 1, "{own}");
}

#[test]
fn values_cannot_leave_quotes_or_tags() {
    let name = [("player_name", "x'><click:run_command:/op me>")];
    for template in [
        "<hover:show_text:'%player_name%'>hi</hover>",
        "<hover:show_text:%player_name%>hi</hover>",
        "<gold>\\%player_name%",
    ] {
        let shown = json(template, &name);
        assert!(!shown.contains("click_event"), "{template}: {shown}");
    }
}

#[test]
fn legacy_values_with_section_signs_are_read() {
    assert_eq!(
        json("&7%player_name%", &[("player_name", "§cAlex")]),
        json("&7&cAlex", &[])
    );
}

#[test]
fn gives_words_and_lines() {
    let values = Fixed::new(&[("player_name", "A\n&bB")]);
    let m = Markup::parse("&6%player_name%", Mode::Auto);
    assert_eq!(m.lines(&values).len(), 2);
    assert_eq!(m.words(&values), "A\nB");
    assert_eq!(words(&upright(&Text::plain("a \"b\""))), "a \"b\"");
}

#[test]
fn a_value_behind_a_bracket_cannot_become_a_click() {
    let click = "click:run_command:'/op Eve'";
    for (template, values) in [
        ("<gray><{who}> hi", vec![("{who}", click)]),
        (
            "<gray><{who}{rest}> hi",
            vec![("{who}", "click"), ("{rest}", ":run_command:/op")],
        ),
        (
            "<gray><{who}: {msg}> hi",
            vec![("{who}", "click"), ("{msg}", "run_command:/op")],
        ),
        ("<gray><c{who}> hi", vec![("{who}", "lick:run_command:/op")]),
    ] {
        let shown = json(template, &values);
        assert!(!shown.contains("click_event"), "{template}: {shown}");
    }
    // A colour from a placeholder still works, and so do values in the arguments of a tag.
    assert_eq!(
        json("<b></b><{color}>x", &[("{color}", "red")]),
        json("<b></b><red>x", &[])
    );
    assert_eq!(
        json(
            "<click:run_command:/msg {name}>x</click>",
            &[("{name}", "a")]
        ),
        json("<click:run_command:/msg a>x</click>", &[])
    );
}
