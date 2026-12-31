pub mod censor;
pub mod client;
pub mod fixtures;
pub mod focus;
pub mod fonts;
pub mod op;
pub mod parity;
pub mod protocol;
pub mod raster;

use std::path::PathBuf;

use greyhack_script_window::{Appearance, Censor, GuiOp, GuiWidgetType, RgbaImage, WindowHost};

pub const WINDOW: i32 = 1;

pub fn create_host() -> WindowHost {
    WindowHost::new(Appearance::game(), Censor::default())
}

/// A host with the ops applied at time 0 and one frame run.
pub fn open(ops: &[GuiOp]) -> WindowHost {
    let mut host = create_host();

    host.apply(ops, 0).expect("the ops apply");
    host.update(0);

    host
}

pub fn create(width: i32, height: i32) -> GuiOp {
    GuiOp::create_window(WINDOW, "Login", "myprogram", width, height)
}

pub fn add(id: &str, widget: GuiWidgetType) -> GuiOp {
    GuiOp::add_widget(WINDOW, id, widget, None)
}

pub fn add_in(id: &str, widget: GuiWidgetType, parent: &str) -> GuiOp {
    GuiOp::add_widget(WINDOW, id, widget, Some(parent))
}

pub fn set(id: &str) -> GuiOp {
    GuiOp::set_widget(WINDOW, id)
}

pub fn show() -> GuiOp {
    GuiOp::show_window(WINDOW)
}

pub fn login_form() -> Vec<GuiOp> {
    vec![
        create(400, 300),
        add("title", GuiWidgetType::Label).with_text("Welcome <b>back</b>"),
        add("user", GuiWidgetType::Input).with_value("bob"),
        add("pass", GuiWidgetType::Password).with_value("secret"),
        add("opts", GuiWidgetType::Row),
        add_in("remember", GuiWidgetType::Checkbox, "opts")
            .with_text("Remember me")
            .with_value("1"),
        add_in("mode", GuiWidgetType::Dropdown, "opts")
            .with_items(&["fast", "safe"])
            .with_value("0"),
        add("ok", GuiWidgetType::Button).with_text("OK"),
        show(),
    ]
}

pub fn gallery() -> Vec<GuiOp> {
    vec![
        create(420, 520),
        add("title", GuiWidgetType::Label).with_text(
            "A <color=#ff8000>label</color> long enough to wrap onto a second line in the window",
        ),
        add("name", GuiWidgetType::Input).with_value("bob"),
        add("secret", GuiWidgetType::Password).with_value("hunter2"),
        add("notes", GuiWidgetType::TextArea)
            .with_value("first line\nsecond line")
            .with_rows(3),
        add("row", GuiWidgetType::Row).with_color("#204060"),
        add_in("check", GuiWidgetType::Checkbox, "row")
            .with_text("Check")
            .with_value("1"),
        add_in("choice", GuiWidgetType::Dropdown, "row")
            .with_items(&["alpha", "beta"])
            .with_value("1"),
        add("items", GuiWidgetType::List)
            .with_items(&["one", "two", "three", "four"])
            .with_value("1")
            .with_rows(3),
        add("load", GuiWidgetType::Progress)
            .with_value("0.4")
            .with_color("#C04040"),
        add("column", GuiWidgetType::Column),
        add_in("go", GuiWidgetType::Button, "column").with_text("Go"),
        add_in("stop", GuiWidgetType::Button, "column")
            .with_text("Stop")
            .with_interactable(false),
        show(),
    ]
}

pub fn reference_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name)
}

pub fn is_updating() -> bool {
    std::env::var_os("UPDATE_REFERENCES").is_some()
}

/// Compares `json` with the reference file, or writes it with `UPDATE_REFERENCES=1`.
pub fn verify_json(name: &str, value: &impl serde::Serialize) {
    let path = reference_path(&format!("{name}.json"));
    let actual = serde_json::to_string_pretty(value).expect("the value serializes") + "\n";

    if is_updating() {
        std::fs::write(&path, actual).expect("a written reference");

        return;
    }

    let reference = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("{}: missing; run with UPDATE_REFERENCES=1", path.display()));

    assert!(
        reference == actual,
        "{name}: differs from {}:\n{actual}",
        path.display()
    );
}

/// Compares the image with the reference PNG, or writes it with `UPDATE_REFERENCES=1`.
pub fn verify_png(name: &str, image: &RgbaImage) {
    let path = reference_path(&format!("{name}.png"));

    if is_updating() {
        std::fs::write(&path, image.encode_png()).expect("a written reference");

        return;
    }

    let bytes = std::fs::read(&path)
        .unwrap_or_else(|_| panic!("{}: missing; run with UPDATE_REFERENCES=1", path.display()));
    let reference = RgbaImage::decode_png(&bytes).expect("a PNG");

    assert_eq!(
        (reference.width, reference.height),
        (image.width, image.height),
        "{name}"
    );
    assert!(
        reference.rgba == image.rgba,
        "{name}: differs from {}",
        path.display()
    );
}
