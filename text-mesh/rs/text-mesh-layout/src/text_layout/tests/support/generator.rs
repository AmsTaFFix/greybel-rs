use text_mesh_core::{Alignment, Color, Run, Style, Text, TextAssetTable};
use text_mesh_test_support::styles::create_plain_style;

use crate::text_layout::test_support::create_primary_font;
use crate::{LineCause, Margin, TextLayout, TextSettings, VerticalAlignment};

pub fn create_layout(runs: Vec<Run>, width: f32) -> Vec<LineCause> {
    let fonts = text_mesh_test_support::fonts::create_font_set(vec![create_primary_font()], &[]);
    let settings = TextSettings {
        font_size: 16.5,
        alignment: Alignment::Left,
        vertical_alignment: VerticalAlignment::Top,
        character_spacing: 0.0,
        word_spacing: 0.0,
        line_spacing: 0.0,
        line_spacing_max: 0.0,
        paragraph_spacing: 0.0,
        word_wrapping: true,
        word_wrapping_ratios: 0.0,
        kerning: false,
        margin: Margin {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        },
    };
    let text = Text { runs };

    TextLayout::new(&fonts, &TextAssetTable::EMPTY, &settings)
        .layout(&text, width, 1000.0)
        .lines
        .into_iter()
        .map(|line| line.cause)
        .collect()
}

pub fn create_style() -> Style {
    create_plain_style(Color::WHITE, 16.5)
}
