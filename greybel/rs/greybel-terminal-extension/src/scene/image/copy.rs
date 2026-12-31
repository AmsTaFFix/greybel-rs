use super::{SceneImage, ShadedPalette};
use crate::{Area, Column, Rgba, Span};

#[derive(Clone, Copy)]
enum Texel {
    Index { index: u16, shade: u8 },
    Color(Rgba),
}

impl SceneImage {
    pub(crate) fn blit(
        &mut self,
        source: &Self,
        area: Area,
        source_area: Area,
        shade: u8,
        palette: &ShadedPalette,
    ) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let first_column = (-i64::from(area.x)).max(0);
        let last_column = i64::from(area.width).min(i64::from(self.width) - i64::from(area.x));
        let first_row = (-i64::from(area.y)).max(0);
        let last_row = i64::from(area.height).min(i64::from(self.height) - i64::from(area.y));

        for row in first_row..last_row {
            let source_y = source_area.y.saturating_add(Self::scale_offset(
                row,
                source_area.height,
                area.height,
            ));

            for column in first_column..last_column {
                let source_x = source_area.x.saturating_add(Self::scale_offset(
                    column,
                    source_area.width,
                    area.width,
                ));

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(
                        i32::try_from(i64::from(area.x) + column).unwrap_or(i32::MAX),
                        i32::try_from(i64::from(area.y) + row).unwrap_or(i32::MAX),
                        texel,
                        shade,
                        palette,
                    );
                }
            }
        }

        self.colors = None;
    }

    pub(crate) fn draw_columns(
        &mut self,
        source: &Self,
        columns: &[Column],
        palette: &ShadedPalette,
    ) {
        let source_height = i64::from(source.height);

        for column in columns {
            let Ok(source_x) = i32::try_from(column.source_x) else {
                continue;
            };
            let (top, bottom) = self.find_visible_rows(column.top, column.height);

            for y in top..bottom {
                let position = i64::from(column.v)
                    + i64::from(column.dv) * (i64::from(y) - i64::from(column.top));
                let source_y =
                    i32::try_from((position >> 16).rem_euclid(source_height)).unwrap_or(0);

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(column.x, y, texel, column.shade, palette);
                }
            }
        }

        self.colors = None;
    }

    pub(crate) fn draw_spans(&mut self, source: &Self, spans: &[Span], palette: &ShadedPalette) {
        let right = i32::try_from(self.width).unwrap_or(i32::MAX);
        let bottom = i32::try_from(self.height).unwrap_or(i32::MAX);
        let source_width = i64::from(source.width);
        let source_height = i64::from(source.height);

        for span in spans {
            if span.y < 0 || span.y >= bottom {
                continue;
            }

            let first = span.x1.max(0);
            let end = span.x2.min(right);

            for x in first..end {
                let offset = i64::from(x) - i64::from(span.x1);
                let u = i64::from(span.u) + i64::from(span.du) * offset;
                let v = i64::from(span.v) + i64::from(span.dv) * offset;
                let source_x = i32::try_from((u >> 16).rem_euclid(source_width)).unwrap_or(0);
                let source_y = i32::try_from((v >> 16).rem_euclid(source_height)).unwrap_or(0);

                if let Some(texel) = source.read(source_x, source_y) {
                    self.draw(x, span.y, texel, span.shade, palette);
                }
            }
        }

        self.colors = None;
    }

    fn read(&self, x: i32, y: i32) -> Option<Texel> {
        let pixel = self.index(x, y)?;

        if !self.overlay.is_empty()
            && let Some(&color) = self.overlay.get(&pixel)
        {
            return Some(Texel::Color(color));
        }

        Some(Texel::Index {
            index: self.indices.get(pixel),
            shade: self.find_shade(pixel),
        })
    }

    fn resolve_pixel(&self, pixel: usize, palette: &ShadedPalette) -> Rgba {
        if !self.overlay.is_empty()
            && let Some(color) = self.overlay.get(&pixel)
        {
            return *color;
        }

        palette
            .row(self.find_shade(pixel))
            .get(usize::from(self.indices.get(pixel)))
            .copied()
            .unwrap_or(Rgba::TRANSPARENT)
    }

    fn draw(&mut self, x: i32, y: i32, texel: Texel, shade: u8, palette: &ShadedPalette) {
        let Some(pixel) = self.index(x, y) else {
            return;
        };

        match texel {
            Texel::Index {
                index,
                shade: texel_shade,
            } => {
                let Some(&color) = palette.colors().get(usize::from(index)) else {
                    return;
                };

                if color.a == 0 {
                    return;
                }

                let shade = Self::combine_shades(texel_shade, shade);

                if color.a == u8::MAX {
                    self.set(pixel, index, shade);

                    return;
                }

                let below = self.resolve_pixel(pixel, palette);

                self.overlay.insert(
                    pixel,
                    palette.row(shade)[usize::from(index)].blend_over(below),
                );
            }
            Texel::Color(color) => {
                if color.a == 0 {
                    return;
                }

                let color = color.darken(shade);
                let color = if color.a == u8::MAX {
                    color
                } else {
                    color.blend_over(self.resolve_pixel(pixel, palette))
                };

                self.overlay.insert(pixel, color);
            }
        }
    }

    fn combine_shades(first: u8, second: u8) -> u8 {
        match (first, second) {
            (u8::MAX, shade) | (shade, u8::MAX) => shade,
            _ => u8::try_from((u16::from(first) * u16::from(second) + 127) / 255).unwrap_or(0),
        }
    }

    fn find_visible_rows(&self, top: i32, height: u32) -> (i32, i32) {
        let bottom = top.saturating_add(i32::try_from(height).unwrap_or(i32::MAX));
        let limit = i32::try_from(self.height).unwrap_or(i32::MAX);

        (top.max(0), bottom.min(limit))
    }

    fn scale_offset(offset: i64, source: u32, target: u32) -> i32 {
        let source_offset =
            u64::try_from(offset).unwrap_or(0) * u64::from(source) / u64::from(target.max(1));

        i32::try_from(source_offset).unwrap_or(i32::MAX)
    }
}
