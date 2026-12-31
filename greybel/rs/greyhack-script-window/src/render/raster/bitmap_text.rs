use crate::layout::Rect;
use crate::render::WindowRaster;
use crate::text::{BitmapFont, BitmapGlyph, TextAlignment, TextStyle, TextVerticalAlignment};

/// A glyph position in device pixels: its bitmap's top left corner.
struct GlyphPosition<'a> {
    glyph: &'a BitmapGlyph,
    left: f32,
    top: f32,
}

impl WindowRaster<'_> {
    /// How far below the rounded baseline the game's glyph bitmaps land, in pixels, as measured on its captures: their
    /// edges blend over two rows.
    const BITMAP_BASELINE_DROP: f32 = 0.5;

    /// A legacy `Text` as Unity draws it with a dynamic font: the glyphs' coverage bitmaps at the text's pixel size, on
    /// one line laid out from the font's ascent and line spacing with integer-pixel advances, each bitmap sampled
    /// bilinearly where it lands.
    /// False, with nothing drawn, when the bitmaps aren't baked at that size or the text needs more than one plain line.
    pub(crate) fn draw_bitmap_text(
        &mut self,
        rect: &Rect,
        text: &str,
        style: &TextStyle,
        clip: Option<&Rect>,
    ) -> bool {
        let Some(font) = style.bitmap_font.as_deref().and_then(BitmapFont::find) else {
            return false;
        };
        let Some(glyphs) = Self::place_bitmap_line(font, text, style, rect, self.pixel_ratio)
        else {
            return false;
        };
        let rect = self.shift(rect);
        let clip = clip.map(|clip| self.shift(clip));
        let ratio = self.pixel_ratio;
        let origin = [rect.x * ratio, rect.y * ratio];
        let color = style.color;
        let alpha = f32::from(color.a) / 255.0;

        for position in glyphs {
            let glyph = position.glyph;

            if glyph.width == 0 || glyph.height == 0 {
                continue;
            }

            let left = origin[0] + position.left;
            let top = origin[1] + position.top;
            #[expect(clippy::cast_precision_loss, reason = "Glyph bitmaps are small")]
            let area = Rect::new(
                (left - 1.0) / ratio,
                (top - 1.0) / ratio,
                (glyph.width as f32 + 2.0) / ratio,
                (glyph.height as f32 + 2.0) / ratio,
            );

            self.blit(&area, clip.as_ref(), |x, y| {
                let coverage =
                    Self::sample_bitmap(glyph, x * ratio - left - 0.5, y * ratio - top - 0.5);
                let alpha = coverage * alpha;

                [
                    f32::from(color.r) * alpha,
                    f32::from(color.g) * alpha,
                    f32::from(color.b) * alpha,
                    255.0 * alpha,
                ]
            });
        }

        true
    }

    /// The glyphs of a single line in device pixels from the rectangle's top left corner; none when the font isn't
    /// baked at the text's pixel size, a character has no bitmap, or the text has markup, line breaks or wraps.
    #[expect(
        clippy::cast_precision_loss,
        reason = "Bitmap edges are small integer pixels"
    )]
    fn place_bitmap_line<'f>(
        font: &'f BitmapFont,
        text: &str,
        style: &TextStyle,
        rect: &Rect,
        ratio: f32,
    ) -> Option<Vec<GlyphPosition<'f>>> {
        let size = style.size * ratio;

        if (size - font.size).abs() > f32::EPSILON * font.size
            || text.contains('\n')
            || (style.is_rich_text && text.contains('<'))
        {
            return None;
        }

        let glyphs: Vec<&BitmapGlyph> = text
            .chars()
            .map(|character| font.glyphs.get(&character))
            .collect::<Option<_>>()?;
        let width: f32 = glyphs.iter().map(|glyph| glyph.advance.round()).sum();
        let (rect_width, rect_height) = (rect.width * ratio, rect.height * ratio);

        if style.has_word_wrap && width > rect_width {
            return None;
        }

        let share = match style.alignment {
            TextAlignment::Left | TextAlignment::Justified => 0.0,
            TextAlignment::Center => 0.5,
            TextAlignment::Right => 1.0,
        };
        let height = font.line_spacing;
        let offset = match style.vertical_alignment {
            TextVerticalAlignment::Top => 0.0,
            TextVerticalAlignment::Bottom => rect_height - height,
            _ => (rect_height - height) / 2.0,
        };
        let baseline = (offset + font.ascent).round() + Self::BITMAP_BASELINE_DROP;
        let mut pen = ((rect_width - width) * share).round();

        Some(
            glyphs
                .into_iter()
                .map(|glyph| {
                    let position = GlyphPosition {
                        glyph,
                        left: pen + glyph.left as f32,
                        top: baseline - glyph.top as f32,
                    };

                    pen += glyph.advance.round();

                    position
                })
                .collect(),
        )
    }

    /// The bitmap's coverage from 0 to 1 at a point in its pixels, bilinearly between their centres, empty outside.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "Bitmap coordinates are small"
    )]
    fn sample_bitmap(glyph: &BitmapGlyph, x: f32, y: f32) -> f32 {
        let texel = |column: i32, row: i32| {
            if column < 0 || row < 0 || column >= glyph.width as i32 || row >= glyph.height as i32 {
                return 0.0;
            }

            f32::from(glyph.alpha[row as usize * glyph.width as usize + column as usize]) / 255.0
        };
        let (column, row) = (x.floor(), y.floor());
        let (right, down) = (x - column, y - row);
        let (column, row) = (column as i32, row as i32);
        let top = texel(column, row) * (1.0 - right) + texel(column + 1, row) * right;
        let bottom = texel(column, row + 1) * (1.0 - right) + texel(column + 1, row + 1) * right;

        top * (1.0 - down) + bottom * down
    }
}
