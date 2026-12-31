use std::collections::HashMap;
use std::sync::LazyLock;

use crate::text::{BitmapFontSpec, FontBake};

/// A legacy font's glyph bitmaps, baked at the font's size, with its line metrics.
#[derive(Debug, Clone)]
pub(crate) struct BitmapFont {
    pub(crate) name: String,
    pub(crate) size: f32,
    pub(crate) ascent: f32,
    pub(crate) line_spacing: f32,
    pub(crate) glyphs: HashMap<char, BitmapGlyph>,
}

/// A glyph's coverage bitmap and where it sits from the pen on the baseline, in integer pixels, y up.
#[derive(Debug, Clone)]
pub(crate) struct BitmapGlyph {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) advance: f32,
    pub(crate) alpha: Vec<u8>,
}

static FONTS: LazyLock<Vec<BitmapFont>> = LazyLock::new(BitmapFont::read_all);

impl BitmapFont {
    /// The legacy font with this name, if baked.
    pub(crate) fn find(name: &str) -> Option<&'static Self> {
        FONTS
            .iter()
            .find(|font| font.name.eq_ignore_ascii_case(name))
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Bitmap edges are integer pixels of a small glyph"
    )]
    fn read_all() -> Vec<Self> {
        let specs = BitmapFontSpec::all();

        FontBake::read_all()
            .into_iter()
            .filter(|(bake, _)| !bake.metrics.is_empty())
            .filter_map(|(bake, atlases)| {
                let spec = specs.iter().find(|spec| spec.name == bake.name)?;
                let glyphs = bake
                    .glyphs
                    .iter()
                    .zip(&bake.metrics)
                    .filter_map(
                        |(&[unicode, x, y, width, height, atlas], &[left, top, advance])| {
                            let pixels = atlases.get(usize::try_from(atlas).ok()?)?;
                            let [atlas_width, atlas_height] =
                                bake.atlases.get(usize::try_from(atlas).ok()?)?;
                            let stride = usize::from(*atlas_width);
                            // Atlas rectangles count rows from the bottom, as Unity's do; the pixels run top down.
                            let top_row = usize::from(*atlas_height) - y as usize - height as usize;
                            let x = x as usize;
                            let alpha = (0..height as usize)
                                .flat_map(|row| {
                                    let start = (top_row + row) * stride + x;

                                    pixels[start..start + width as usize].iter().copied()
                                })
                                .collect();

                            Some((
                                char::from_u32(unicode)?,
                                BitmapGlyph {
                                    left: left.floor() as i32,
                                    top: top.ceil() as i32,
                                    width,
                                    height,
                                    advance,
                                    alpha,
                                },
                            ))
                        },
                    )
                    .collect();

                Some(Self {
                    name: bake.name,
                    size: f32::from(spec.font_size),
                    ascent: spec.ascent,
                    line_spacing: spec.line_spacing,
                    glyphs,
                })
            })
            .collect()
    }
}
