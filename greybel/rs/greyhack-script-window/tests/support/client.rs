use greyhack_script_window::{GuiWidgetType, PageOutcome, WindowAction, WindowHost};

use super::{add, create, open, show};

pub fn click(host: &mut WindowHost, id: &str) {
    host.perform(&WindowAction::Click { id: id.to_owned() })
        .expect("the click");
}

pub fn outcomes(host: &WindowHost) -> Vec<PageOutcome> {
    host.window()
        .or_else(|| host.former_windows().last())
        .expect("a window")
        .events()
        .log()
        .iter()
        .map(|event| event.outcome)
        .collect()
}

pub fn two_buttons() -> WindowHost {
    open(&[
        create(400, 300),
        add("a", GuiWidgetType::Button),
        add("b", GuiWidgetType::Button),
        show(),
    ])
}
