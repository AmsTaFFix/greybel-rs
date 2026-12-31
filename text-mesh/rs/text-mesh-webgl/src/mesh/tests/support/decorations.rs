use text_mesh_core::{Color, Style};
use text_mesh_font::{FontSet, Glyph, GlyphMetrics, GlyphRect};
use text_mesh_test_support::styles::create_plain_style;

use crate::mesh::character::Character;
use crate::mesh::decorations::{DecorationMeshBuilder, LineEnds};
use crate::mesh::point::Point;
use crate::mesh::{Vertex, test_support};

pub fn create_font_set() -> FontSet {
    let mut font = test_support::create_sdf_font("Primary SDF");

    font.face.underline_offset = -3.0;
    font.face.underline_thickness = 2.0;
    font.face.strikethrough_offset = 8.0;

    let font = font.with_glyphs([Glyph {
        character: '_',
        metrics: GlyphMetrics {
            width: 10.0,
            ..GlyphMetrics::default()
        },
        rect: GlyphRect {
            x: 10,
            y: 20,
            width: 10,
            height: 3,
            atlas: 0,
        },
    }]);

    text_mesh_test_support::fonts::create_font_set(vec![font], &[])
}

pub const fn create_style() -> Style {
    create_plain_style(Color::WHITE, 20.0)
}

pub fn create_character(code: char, left: f32, style: Style) -> Character {
    Character {
        style,
        bottom_left: Point::new(left, -28.0),
        top_right: Point::new(left + 20.0, -2.0),
        baseline: -20.0,
        ascender: -4.0,
        descender: -26.0,
        ..test_support::create_character(code)
    }
}

pub fn build_decoration_vertices(fonts: &FontSet, characters: &[Character]) -> Vec<Vertex> {
    let lines = [LineEnds {
        last: characters.len() - 1,
        last_visible: characters.len() - 1,
    }];
    let mut decorations =
        DecorationMeshBuilder::new(fonts, Color::WHITE, characters, &lines, [0.0; 2]);

    for index in 0..characters.len() {
        decorations.process_character(index, 1.0);
    }

    decorations.into_vertices()
}
