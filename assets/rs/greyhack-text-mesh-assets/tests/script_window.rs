use greyhack_text_mesh_assets::{FontFile, ScriptWindowStyle};
use serde_json::Value;

fn read_setup() -> Value {
    serde_json::from_str(ScriptWindowStyle::game_setup()).expect("script-window.json is JSON")
}

fn find_node<'a>(prefab: &'a Value, path: &str) -> &'a Value {
    path.split('/')
        .filter(|name| !name.is_empty())
        .fold(prefab, |node, name| {
            node["children"]
                .as_array()
                .and_then(|children| children.iter().find(|child| child["name"] == name))
                .unwrap_or_else(|| panic!("the prefab has no {path}"))
        })
}

fn find_widget<'a>(setup: &'a Value, kind: &str) -> &'a Value {
    setup["widgets"]
        .as_array()
        .and_then(|widgets| widgets.iter().find(|widget| widget["type"] == kind))
        .map(|widget| &widget["prefab"])
        .unwrap_or_else(|| panic!("script-window.json has no {kind} widget"))
}

#[test]
fn should_hold_a_widget_prefab_for_every_widget_type_in_its_order() {
    let setup = read_setup();

    let kinds: Vec<&str> = setup["widgets"]
        .as_array()
        .expect("widgets is a list")
        .iter()
        .filter_map(|widget| widget["type"].as_str())
        .collect();

    assert_eq!(
        kinds,
        [
            "Label", "Button", "Input", "Password", "Checkbox", "Dropdown", "List", "Progress",
            "Row", "Column", "TextArea"
        ]
    );
}

#[test]
fn should_read_the_window_frame_and_content_layout() {
    let setup = read_setup();
    let window = &setup["window"];

    let title = &find_node(window, "Dialog/Container/Title")["components"]["LayoutElement"];
    let viewport =
        &find_node(window, "Dialog/Container/Viewport")["components"]["VerticalLayoutGroup"];
    let content = &find_node(
        window,
        "Dialog/Container/Viewport/Scroll View/Viewport/Content",
    )["components"]["VerticalLayoutGroup"];

    assert_eq!(
        (
            title["preferredHeight"].as_f64(),
            viewport["padding"]["left"].as_f64(),
            content["spacing"].as_f64()
        ),
        (Some(35.0), Some(16.0), Some(8.0))
    );
}

#[test]
fn should_read_the_input_fields_line_types_and_limits() {
    let setup = read_setup();

    let fields: Vec<(&Value, &Value, &Value)> = ["Input", "Password", "TextArea"]
        .iter()
        .map(|kind| {
            let field = &find_widget(&setup, kind)["components"]["TMP_InputField"];

            (
                &field["lineType"],
                &field["characterLimit"],
                &field["contentType"],
            )
        })
        .collect();

    assert_eq!(
        fields,
        [
            (
                &Value::from("SingleLine"),
                &Value::from(256),
                &Value::from("Standard")
            ),
            (
                &Value::from("SingleLine"),
                &Value::from(256),
                &Value::from("Password")
            ),
            (
                &Value::from("MultiLineNewline"),
                &Value::from(2000),
                &Value::from("Custom")
            ),
        ]
    );
}

#[test]
fn should_name_a_theme_colour_for_every_theme_target() {
    let setup = read_setup();
    let theme = setup["theme"].as_object().expect("theme is a map");

    let unknown_keys: Vec<&str> = setup["themeTargets"]
        .as_array()
        .expect("themeTargets is a list")
        .iter()
        .filter_map(|target| target["key"].as_str())
        .filter(|key| !matches!(*key, "white" | "clear") && !theme.contains_key(*key))
        .collect();

    assert_eq!(theme.len(), 42);
    assert!(unknown_keys.is_empty(), "{unknown_keys:?}");
}

#[test]
fn should_have_a_font_file_for_every_window_font() {
    let setup = read_setup();

    let missing_fonts: Vec<&str> = setup["fonts"]
        .as_object()
        .expect("fonts is a map")
        .keys()
        .map(String::as_str)
        .filter(|name| FontFile::find(name).is_none())
        .collect();

    assert!(missing_fonts.is_empty(), "{missing_fonts:?}");
}
