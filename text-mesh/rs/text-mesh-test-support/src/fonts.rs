use std::borrow::Cow;

use text_mesh_font::{FontAsset, FontSet, Glyph, GlyphMetrics, GlyphRect, SpriteAsset};

#[must_use]
pub fn create_font_set(fonts: Vec<FontAsset>, global_fallbacks: &[usize]) -> FontSet {
    FontSet {
        fonts: Cow::Owned(fonts),
        primary: 0,
        global_fallbacks: Cow::Owned(global_fallbacks.to_vec()),
        missing_glyph: '?',
        sprites: SpriteAsset::default(),
    }
}

#[must_use]
pub fn create_font(
    name: &'static str,
    characters: &str,
    advance: f32,
    fallbacks: &[usize],
) -> FontAsset {
    FontAsset {
        name: Cow::Borrowed(name),
        fallbacks: Cow::Owned(fallbacks.to_vec()),
        ..FontAsset::default()
    }
    .with_glyphs(characters.chars().map(|character| Glyph {
        character,
        metrics: GlyphMetrics {
            advance,
            ..GlyphMetrics::default()
        },
        rect: GlyphRect::default(),
    }))
}
