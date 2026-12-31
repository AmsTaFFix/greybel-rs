use greyhack_script_window::{GuiOp, GuiWidgetType, Key, WindowHost};

use crate::support::create_host;

/// A program of `greybel-runtime/tests/game/script_window/`, as the ops the game's `GuiState` sends for it, with the
/// widgets its captures focus (`""` focuses none).
pub struct ScriptWindowFixture {
    pub name: &'static str,
    pub focuses: &'static [&'static str],
    pub ops: Vec<GuiOp>,
}

const WINDOW: i32 = 1;

fn create(name: &str, width: i32, height: i32) -> GuiOp {
    GuiOp::create_window(WINDOW, name, &format!("gui_{name}"), width, height)
}

fn add(id: &str, widget: GuiWidgetType) -> GuiOp {
    GuiOp::add_widget(WINDOW, id, widget, None)
}

fn add_in(id: &str, widget: GuiWidgetType, parent: &str) -> GuiOp {
    GuiOp::add_widget(WINDOW, id, widget, Some(parent))
}

fn show() -> GuiOp {
    GuiOp::show_window(WINDOW)
}

impl ScriptWindowFixture {
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "One fixture per program")]
    pub fn all() -> Vec<Self> {
        use GuiWidgetType::{
            Button, Checkbox, Column, Dropdown, Input, Label, List, Password, Progress, Row,
            TextArea,
        };

        let text_area_lines: Vec<String> = (1..12)
            .map(|line| format!("Text area line {line}"))
            .collect();

        vec![
            Self {
                name: "empty",
                focuses: &[""],
                ops: vec![create("empty", 300, 200), show()],
            },
            Self {
                name: "widgets",
                focuses: &[""],
                ops: vec![
                    create("widgets", 420, 720),
                    add("label", Label)
                        .with_text("A label with <b>rich</b> <color=#FFD700>text</color>"),
                    add("button", Button).with_text("Button"),
                    add("input", Input).with_value("Input text"),
                    add("password", Password).with_value("secret"),
                    add("checkbox", Checkbox)
                        .with_text("Checkbox")
                        .with_value("1"),
                    add("dropdown", Dropdown)
                        .with_items(&["First", "Second", "Third"])
                        .with_value("1"),
                    add("list", List)
                        .with_items(&["One", "Two", "Three", "Four"])
                        .with_value("2")
                        .with_rows(4),
                    add("progress", Progress).with_value("0.4"),
                    add("row", Row),
                    add_in("left", Button, "row").with_text("Left"),
                    add_in("right", Button, "row").with_text("Right"),
                    add("column", Column),
                    add_in("first", Label, "column").with_text("First line"),
                    add_in("second", Label, "column").with_text("Second line"),
                    add("textarea", TextArea)
                        .with_value("Line 1\nLine 2\nLine 3")
                        .with_rows(3),
                    show(),
                ],
            },
            Self {
                name: "colors",
                focuses: &[""],
                ops: vec![
                    create("colors", 400, 360),
                    add("button", Button)
                        .with_text("Colored")
                        .with_color("#AA3300"),
                    add("progress", Progress)
                        .with_value("0.6")
                        .with_color("#33CC66"),
                    add("row", Row).with_color("#203040"),
                    add_in("row_label", Label, "row").with_text("In a row"),
                    add_in("row_button", Button, "row").with_text("Row"),
                    add("column", Column).with_color("#402030"),
                    add_in("column_label", Label, "column").with_text("In a column"),
                    add("plain", Button).with_text("Plain"),
                    show(),
                ],
            },
            Self {
                name: "states",
                focuses: &[""],
                ops: vec![
                    create("states", 400, 420),
                    add("before", Label).with_text("Before"),
                    add("hidden", Label).with_text("Hidden").with_visible(false),
                    add("button", Button)
                        .with_text("Disabled")
                        .with_interactable(false),
                    add("input", Input)
                        .with_value("Disabled input")
                        .with_interactable(false),
                    add("checkbox", Checkbox)
                        .with_text("Disabled checkbox")
                        .with_value("1")
                        .with_interactable(false),
                    add("dropdown", Dropdown)
                        .with_items(&["Disabled"])
                        .with_value("0")
                        .with_interactable(false),
                    add("after", Label).with_text("After"),
                    show(),
                ],
            },
            Self {
                name: "focus",
                focuses: &["input", "button", "checkbox"],
                ops: vec![
                    create("focus", 360, 260),
                    add("input", Input).with_value("Focused"),
                    add("button", Button).with_text("Button"),
                    add("checkbox", Checkbox)
                        .with_text("Checkbox")
                        .with_value("0"),
                    show(),
                ],
            },
            Self {
                name: "wrap",
                focuses: &[""],
                ops: vec![
                    create("wrap", 260, 320),
                    add("label", Label).with_text(
                        "A long label that wraps over several lines inside a narrow window",
                    ),
                    add("button", Button).with_text("A button with a text too long to fit"),
                    add("dropdown", Dropdown)
                        .with_items(&["An item too long for the dropdown"])
                        .with_value("0"),
                    add("checkbox", Checkbox)
                        .with_text("A checkbox whose label is long")
                        .with_value("1"),
                    show(),
                ],
            },
            Self {
                name: "progress",
                focuses: &[""],
                ops: vec![
                    create("progress", 320, 240),
                    add("empty", Progress).with_value("0"),
                    add("half", Progress).with_value("0.5"),
                    add("full", Progress).with_value("1"),
                    add("colored", Progress)
                        .with_value("0.75")
                        .with_color("#3366FF"),
                    show(),
                ],
            },
            Self {
                name: "items",
                focuses: &["", "dropdown"],
                ops: vec![
                    create("items", 360, 420),
                    add("dropdown", Dropdown)
                        .with_items(&["Alpha", "Beta", "Gamma", "Delta"])
                        .with_value("2"),
                    add("list", List)
                        .with_items(&["One", "Two", "Three", "Four", "Five", "Six"])
                        .with_value("1")
                        .with_rows(3),
                    add("unselected", List)
                        .with_items(&["Red", "Green"])
                        .with_value("-1")
                        .with_rows(3),
                    show(),
                ],
            },
            Self {
                name: "textarea",
                focuses: &[""],
                ops: vec![
                    create("textarea", 360, 300),
                    add("long", TextArea)
                        .with_value(&text_area_lines.join("\n"))
                        .with_rows(4),
                    add("empty", TextArea).with_value("").with_rows(3),
                    show(),
                ],
            },
        ]
    }

    /// The fixture's window after its ops and a frame, with `focus` selected as Tab selects it.
    #[must_use]
    pub fn open(&self, focus: &str) -> WindowHost {
        let mut host = create_host();

        host.apply(&self.ops, 0).expect("the fixture's ops apply");
        host.update(0);

        if !focus.is_empty() {
            let order: Vec<String> = host
                .window()
                .expect("the window")
                .focus_order()
                .into_iter()
                .map(str::to_owned)
                .collect();
            let position = order
                .iter()
                .position(|id| id == focus)
                .expect("the focus is in the chain");

            for _ in 0..=position {
                host.key_down(Key::Tab, false);
            }
        }

        host
    }

    #[must_use]
    pub fn stem(&self, focus: &str) -> String {
        if focus.is_empty() {
            self.name.to_owned()
        } else {
            format!("{}-{focus}", self.name)
        }
    }
}
