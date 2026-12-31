use greyhack_script_window::{GuiOp, GuiWidgetType};
use greyhack_script_window_web::ScriptWindowView;
use serde_json::Value;

pub fn request_ops() -> Vec<GuiOp> {
    vec![
        GuiOp::create_window(4, "Ask", "ask", 300, 200),
        GuiOp::add_widget(4, "name", GuiWidgetType::Input, None).with_value("bob"),
        GuiOp::add_widget(4, "ok", GuiWidgetType::Button, None).with_text("OK"),
        GuiOp::show_window(4),
    ]
}

pub fn open() -> ScriptWindowView {
    let mut view = ScriptWindowView::new(None, None).expect("the bundle's setup");

    view.apply(&GuiOp::write(&request_ops()), 0.0)
        .expect("the ops apply");
    view.update(0.0);

    view
}

pub fn parse(json: &str) -> Value {
    serde_json::from_str(json).expect("JSON")
}
