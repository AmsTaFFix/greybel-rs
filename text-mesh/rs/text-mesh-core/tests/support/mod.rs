#![allow(dead_code)]

pub mod sprites;

use std::borrow::Cow;

pub use text_mesh_core::Color;
use text_mesh_core::{
    LayoutChange, Length, Run, Style, Text, TextAssetTable, TextComponent, TextStyle,
};

pub const BASE_SIZE: f32 = 20.0;

pub static ASSETS: TextAssetTable = TextAssetTable {
    fonts: Cow::Borrowed(&[
        Cow::Borrowed("LiberationSans SDF"),
        Cow::Borrowed("SourceCodePro-Regular SDF"),
    ]),
    materials: Cow::Borrowed(&[
        Cow::Borrowed("LiberationSans SDF - Outline"),
        Cow::Borrowed("SourceCodePro-Regular SDF"),
    ]),
    sprites: Cow::Borrowed(&[
        Cow::Borrowed("caret"),
        Cow::Borrowed("caret"),
        Cow::Borrowed("caret"),
    ]),
    styles: Cow::Borrowed(&[
        TextStyle {
            name: Cow::Borrowed("H1"),
            open_markup: Cow::Borrowed("<size=2em><b><#40ff80>*"),
            close_markup: Cow::Borrowed("*</size></b></color>"),
        },
        TextStyle {
            name: Cow::Borrowed("C1"),
            open_markup: Cow::Borrowed("<color=#ffff40>"),
            close_markup: Cow::Borrowed("</color>"),
        },
        TextStyle {
            name: Cow::Borrowed("C3"),
            open_markup: Cow::Borrowed("<color=#80A0FF><b>"),
            close_markup: Cow::Borrowed("</color></b>"),
        },
        TextStyle {
            name: Cow::Borrowed("Escaped"),
            open_markup: Cow::Borrowed("\\u0041\\n"),
            close_markup: Cow::Borrowed(""),
        },
    ]),
};

pub fn create_component() -> TextComponent<'static> {
    create_component_with_color(Color::WHITE)
}

pub fn create_component_with_color(color: Color) -> TextComponent<'static> {
    TextComponent::new(color, BASE_SIZE, &ASSETS)
}

pub fn parse(text: &str) -> Text {
    create_component().parse(text)
}

pub fn parse_plain_text(text: &str) -> String {
    parse(text).to_plain_text()
}

pub fn parse_styles(text: &str) -> Vec<(String, Style)> {
    parse_component_styles(&create_component(), text)
}

pub fn parse_component_styles(component: &TextComponent, text: &str) -> Vec<(String, Style)> {
    component
        .parse(text)
        .runs
        .into_iter()
        .filter_map(|run| match run {
            Run::Text { text, style } => Some((text, style)),
            _ => None,
        })
        .collect()
}

pub fn find_style(text: &str, part: &str) -> Style {
    find_component_style(&create_component(), text, part)
}

pub fn find_component_style(component: &TextComponent, text: &str, part: &str) -> Style {
    parse_component_styles(component, text)
        .into_iter()
        .find(|(run, _)| run.contains(part))
        .map(|(_, style)| style)
        .unwrap_or_else(|| panic!("no run contains {part:?} in {text:?}"))
}

pub fn parse_pen_moves(text: &str) -> Vec<String> {
    parse(text)
        .runs
        .into_iter()
        .filter_map(|run| match run {
            Run::Position {
                x: Length::Pixels(x),
            } => Some(format!("pos {x:.2}px")),
            Run::Position {
                x: Length::Percentage(x),
            } => Some(format!("pos {x:.2}%")),
            Run::Space { width } => Some(format!("space {width:.2}px")),
            _ => None,
        })
        .collect()
}

pub fn parse_layout_changes(text: &str) -> Vec<LayoutChange> {
    parse(text)
        .runs
        .into_iter()
        .filter_map(|run| match run {
            Run::Layout(change) => Some(change),
            _ => None,
        })
        .collect()
}

pub fn inspect_issues(text: &str) -> Vec<text_mesh_core::TagIssue> {
    create_component().inspect(text).issues
}
