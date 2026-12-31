use greyhack_script_window::{GuiOp, GuiOpType, GuiWidgetType};

use crate::support::op::GAME_JSON;

#[test]
fn should_decode_the_game_json() {
    let ops = GuiOp::parse(GAME_JSON).expect("the game's JSON decodes");

    assert_eq!(
        ops,
        [
            GuiOp::create_window(3, "Login", "login", 400, 300),
            GuiOp::add_widget(3, "mode", GuiWidgetType::Dropdown, Some("opts"))
                .with_value("1")
                .with_items(&["a", "b"])
                .with_interactable(false),
        ]
    );
}

#[test]
fn should_write_the_game_json() {
    let ops = GuiOp::parse(GAME_JSON).expect("the game's JSON decodes");

    assert_eq!(GuiOp::write(&ops), GAME_JSON);
}

#[test]
fn should_decode_missing_fields_as_defaults() {
    let ops = GuiOp::parse(r#"[{"op":3,"window":2}]"#).expect("a short op decodes");

    assert_eq!(ops, [GuiOp::show_window(2)]);
    assert_eq!(ops[0].op, GuiOpType::ShowWindow);
}

#[test]
fn should_reject_an_unknown_widget_type() {
    let error = GuiOp::parse(r#"[{"op":1,"window":1,"id":"x","widget":11}]"#)
        .expect_err("widget 11 has no prefab");

    assert!(
        error.to_string().contains("11 is no GuiWidgetType"),
        "{error}"
    );
}
