use greyhack_script_window::{Appearance, Censor, GuiOp, GuiWidgetType, WindowHost};

fn main() {
    let mut host = WindowHost::new(Appearance::game(), Censor::default());
    let ops = vec![
        GuiOp::create_window(1, "empty", "gui_empty", 300, 200),
        GuiOp::add_widget(1, "button", GuiWidgetType::Button, None)
            .with_text("Button")
            .with_interactable(false),
        GuiOp::add_widget(1, "input", GuiWidgetType::Input, None)
            .with_value("x")
            .with_interactable(false),
        GuiOp::show_window(1),
    ];

    host.apply(&ops, 0).expect("the ops apply");
    host.update(0);

    let list = host.window().expect("a window").display_list();

    println!("{}", serde_json::to_string_pretty(&list).expect("json"));
    std::fs::write(
        "/tmp/dump.png",
        host.window().expect("a window").draw(1.0).encode_png(),
    )
    .expect("png");
}
