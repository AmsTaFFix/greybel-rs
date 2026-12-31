use greyhack_script_window_web::ScriptWindowView;

use crate::support::{open, parse};

#[test]
fn should_send_the_events_of_keys_as_json() {
    let mut view = open();

    view.key_down("Tab", false);
    view.key_down("End", false);
    view.type_text("!");
    view.key_down("Tab", false);
    view.key_down(" ", false);

    assert_eq!(
        parse(&view.update(16.0)),
        parse(r#"[{"window":4,"id":"ok","type":0,"values":{"name":"bob!"}}]"#)
    );
}

#[test]
fn should_give_the_display_list_and_hit_tests() {
    let view = open();
    let list = parse(&view.display_list().expect("a window"));
    let regions = list["regions"].as_array().expect("regions");
    let ok = regions
        .iter()
        .find(|region| region["part"] == parse(r#"{"kind":"widget","id":"ok"}"#))
        .expect("the button's region");
    let read = |axis: &str| {
        ok["rect"][axis]
            .to_string()
            .parse::<f32>()
            .expect("a coordinate")
            + 2.0
    };
    let (x, y) = (read("x"), read("y"));

    assert_eq!(list["focus"], parse(r#"["name","ok"]"#));
    assert_eq!(view.focus_order(), r#"["name","ok"]"#);
    assert_eq!(
        view.hit_test(x, y).as_deref(),
        Some(r#"{"kind":"widget","id":"ok"}"#)
    );
}

#[test]
fn should_paint_the_window() {
    let view = open();

    // The 300 by 200 window with the 8 unit glow around it.
    assert_eq!(view.paint(2.0).map(|rgba| rgba.len()), Some(632 * 432 * 4));
}

#[test]
fn should_refuse_bad_input() {
    let mut view = open();

    assert!(view.apply("[{\"op\":9}]", 0.0).is_err());
    assert_eq!(
        view.perform(r#"{"click":{"id":"name"}}"#),
        Err("widget name (input) can't be clicked".to_owned())
    );
    assert!(ScriptWindowView::new(Some("{\"ip\":1}".to_owned()), None).is_err());
}

#[test]
fn should_give_the_values_typed_before_any_event() {
    let mut view = open();

    view.key_down("Tab", false);
    view.key_down("End", false);
    view.type_text("!");

    assert_eq!(
        view.values().map(|values| parse(&values)),
        Some(parse(r#"{"name":"bob!"}"#))
    );
    assert_eq!(parse(&view.update(16.0)), parse("[]"));

    view.close();
    view.update(32.0);

    assert_eq!(view.values(), None);
}

#[test]
fn should_close_with_a_close_event() {
    let mut view = open();

    view.close();

    assert_eq!(parse(&view.update(5.0))[0]["type"], 1);
    assert!(!view.has_window());
}
