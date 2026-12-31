use text_mesh_core::{Color, Style};
use text_mesh_font::FontSet;
use text_mesh_test_support::styles::create_plain_style;

use crate::text_layout::test_support::create_primary_font;

pub const fn create_style() -> Style {
    create_plain_style(Color::WHITE, 16.5)
}

pub fn create_font_set() -> FontSet {
    text_mesh_test_support::fonts::create_font_set(vec![create_primary_font()], &[])
}
