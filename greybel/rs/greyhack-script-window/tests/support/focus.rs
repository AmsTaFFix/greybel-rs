use greyhack_script_window::{GuiWidgetType, Key, Rect, WindowHost};

use super::{add, add_in, create, open, show};

pub fn form() -> WindowHost {
    open(&[
        create(400, 500),
        add("title", GuiWidgetType::Label).with_text("Title"),
        add("first", GuiWidgetType::Button).with_text("First"),
        add("name", GuiWidgetType::Input).with_value("bob"),
        add("row", GuiWidgetType::Row),
        add_in("check", GuiWidgetType::Checkbox, "row").with_text("Check"),
        add_in("drop", GuiWidgetType::Dropdown, "row").with_items(&["a", "b"]),
        add("list", GuiWidgetType::List)
            .with_items(&["x"])
            .with_rows(3),
        add("bar", GuiWidgetType::Progress),
        add("off", GuiWidgetType::Button).with_interactable(false),
        add("box", GuiWidgetType::Column).with_visible(false),
        add_in("hidden", GuiWidgetType::Button, "box"),
        add("notes", GuiWidgetType::TextArea),
        show(),
    ])
}

pub fn selection(host: &WindowHost) -> Option<String> {
    host.window()
        .and_then(|window| window.selection_id())
        .map(|(id, _)| id.to_owned())
}

pub fn edit(host: &WindowHost) -> Option<String> {
    host.window()
        .and_then(|window| window.edit_target())
        .map(str::to_owned)
}

pub fn tab(host: &mut WindowHost, count: usize, is_shift: bool) -> Vec<Option<String>> {
    (0..count)
        .map(|_| {
            host.key_down(Key::Tab, is_shift);

            selection(host)
        })
        .collect()
}

pub fn rect(host: &WindowHost, id: &str) -> Rect {
    host.window()
        .expect("the window")
        .snapshot()
        .widgets
        .into_iter()
        .find(|widget| widget.id == id)
        .and_then(|widget| widget.rect)
        .expect("laid out")
}

pub fn ids(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|name| Some((*name).to_owned())).collect()
}
