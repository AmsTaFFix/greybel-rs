#![allow(dead_code)]

pub mod layout;

use std::borrow::Cow;

use text_mesh_ansi::AnsiRenderer;
use text_mesh_core::{Color, TextAssetTable, TextComponent};

pub static ASSETS: TextAssetTable = TextAssetTable {
    sprites: Cow::Borrowed(&[Cow::Borrowed("caret")]),
    ..TextAssetTable::EMPTY
};

pub fn create_component() -> TextComponent<'static> {
    TextComponent::new(Color::WHITE, 20.0, &ASSETS)
}

pub fn create_renderer() -> AnsiRenderer<'static> {
    AnsiRenderer::new(create_component(), Color::BLACK)
}

pub fn render(text: &str) -> String {
    create_renderer().render(&create_component().parse(text))
}

pub fn render_painted(text: &str) -> String {
    create_renderer()
        .with_painted_background()
        .render(&create_component().parse(text))
}

pub fn render_with_layout(text: &str, columns: usize) -> String {
    let setup = text_mesh_test_support::setup();
    let component = TextComponent::new(Color::WHITE, setup.settings.font_size, &setup.assets);

    AnsiRenderer::new(component, Color::BLACK)
        .with_cells(setup.cells())
        .with_layout(setup.text_layout(), columns)
        .render(&component.parse(text))
}
