use greyhack_terminal_text::TerminalView;

pub const WIDTH: f32 = 1000.0;
pub const HEIGHT: f32 = 300.0;

pub fn create_output(count: usize) -> String {
    (0..count)
        .map(|index| format!("<color=#ff0000>line</color> {index}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn create_view(text: &str) -> TerminalView {
    let mut view = TerminalView::new(WIDTH, HEIGHT);

    view.set_text(text);

    view
}
