use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME, TEXT_ASSETS};
use text_mesh_ansi::AnsiRenderer;
use text_mesh_core::{LineSplitRule, TerminalOutput};
use text_mesh_layout::TextLayout;

#[must_use]
pub fn render_ansi_text(text: &str, columns: u16, split_rule: LineSplitRule) -> String {
    let theme = &*TERMINAL_THEME;
    let renderer = AnsiRenderer::new(theme.create_component(&TEXT_ASSETS), theme.background)
        .with_cells(theme.cells)
        .with_split_rule(split_rule);

    if columns == 0 {
        return renderer.render_terminal(text);
    }

    let layout = TextLayout::new(
        &TERMINAL_TEXT.font_set,
        &TEXT_ASSETS,
        &TERMINAL_TEXT.settings,
    );

    renderer
        .with_layout(layout, columns.into())
        .render_terminal(text)
}

#[must_use]
pub fn render_plain_text(text: &str, split_rule: LineSplitRule) -> String {
    let component = TERMINAL_THEME.create_component(&TEXT_ASSETS);

    TerminalOutput::new(text)
        .with_split_rule(split_rule)
        .lines()
        .iter()
        .map(|line| component.parse(line).to_plain_text())
        .collect::<Vec<_>>()
        .join("\n")
}
