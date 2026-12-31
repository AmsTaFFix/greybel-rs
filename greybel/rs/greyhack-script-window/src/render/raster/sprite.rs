use tiny_skia::{FillRule, LineCap, LineJoin, Mask, PathBuilder, Pixmap, Stroke};

use crate::layout::Rect;
use crate::render::{SpriteImage, TextureFilter, WindowRaster};
use crate::style::{Rgba, SpriteMetrics};

impl<'a> WindowRaster<'a> {
    /// The sprite's pixels multiplied by the colour, cached per colour.
    pub(crate) fn tint(
        &mut self,
        name: &str,
        metrics: &SpriteMetrics,
        color: Rgba,
    ) -> Option<Pixmap> {
        if let Some(image) = self.tint_cache.get(&(name.to_owned(), color)) {
            return Some(image.clone());
        }

        let mut image = SpriteImage::find(name, metrics)?;

        for pixel in image.pixels_mut() {
            // Premultiplied: each colour channel takes the tint's channel and its alpha.
            let scale = |channel: u8, by: u8, alpha: u8| {
                let value = u32::from(channel) * u32::from(by) * u32::from(alpha);

                u8::try_from((value + 32_512) / 65_025).unwrap_or(u8::MAX)
            };
            let product = tiny_skia::PremultipliedColorU8::from_rgba(
                scale(pixel.red(), color.r, color.a),
                scale(pixel.green(), color.g, color.a),
                scale(pixel.blue(), color.b, color.a),
                scale(pixel.alpha(), color.a, u8::MAX),
            );

            if let Some(product) = product {
                *pixel = product;
            }
        }

        self.tint_cache
            .insert((name.to_owned(), color), image.clone());

        Some(image)
    }

    /// Unity's sliced mesh: the corners as they are, the edges stretched along themselves and the middle both ways, the
    /// UVs on the fractional texture rectangle, and the texture filtered at each covered pixel's centre for the texels
    /// the pixel spans along each axis.
    #[expect(
        clippy::too_many_arguments,
        reason = "The arguments are the display list item's fields"
    )]
    pub(crate) fn draw_nine_slice(
        &mut self,
        image: &Pixmap,
        metrics: &SpriteMetrics,
        rect: &Rect,
        padding: &[f32; 4],
        border: &[f32; 4],
        has_fill_center: bool,
        clip: Option<&Rect>,
        texel_rect: TexelRect,
    ) {
        let [width, height] = texel_rect.size;
        let [left, bottom, right, top] = metrics.texture_border();
        let source_x = [0.0, left, width - right, width];
        let source_y = [0.0, top, height - bottom, height];
        let target_x = [
            padding[0],
            border[0],
            rect.width - border[2],
            rect.width - padding[2],
        ];
        let target_y = [
            padding[3],
            border[3],
            rect.height - border[1],
            rect.height - padding[1],
        ];
        let map = |position: f32, target: &[f32; 4], source: &[f32; 4]| {
            let cell = (0..3)
                .find(|&cell| position < target[cell + 1])
                .unwrap_or(2);
            let span = target[cell + 1] - target[cell];
            let share = if span > 0.0 {
                (position - target[cell]) / span
            } else {
                0.0
            };

            (
                cell,
                source[cell] + (source[cell + 1] - source[cell]) * share,
            )
        };

        let quad = Rect::new(
            rect.x + target_x[0],
            rect.y + target_y[0],
            target_x[3] - target_x[0],
            target_y[3] - target_y[0],
        );

        let filter = TextureFilter::new(image, metrics.texture, &self.appearance.setup().quality);
        let ratio = self.pixel_ratio;
        let texels_per_pixel = |cell: usize, target: &[f32; 4], source: &[f32; 4]| {
            let span = (target[cell + 1] - target[cell]) * ratio;

            if span > 0.0 {
                (source[cell + 1] - source[cell]) / span
            } else {
                0.0
            }
        };

        self.blit(&quad, clip, |x, y| {
            let (column, sprite_x) = map(x - rect.x, &target_x, &source_x);
            let (row, sprite_y) = map(y - rect.y, &target_y, &source_y);

            if column == 1 && row == 1 && !has_fill_center {
                return [0.0; 4];
            }

            filter.sample(
                texel_rect.origin[0] + sprite_x,
                texel_rect.origin[1] + sprite_y,
                [
                    texels_per_pixel(column, &target_x, &source_x),
                    texels_per_pixel(row, &target_y, &source_y),
                ],
            )
        });
    }

    /// Bilinear sample of premultiplied pixels at a point in pixel units, clamped at the edges.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Sprite coordinates are small and clamped"
    )]
    pub(crate) fn sample(image: &Pixmap, x: f32, y: f32) -> [f32; 4] {
        let (width, height) = (image.width(), image.height());
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (share_x, share_y) = (x - left, y - top);
        let clamp_x = |value: f32| value.clamp(0.0, (width - 1) as f32) as u32;
        let clamp_y = |value: f32| value.clamp(0.0, (height - 1) as f32) as u32;
        let texel = |column: f32, row: f32| {
            let pixel = image
                .pixel(clamp_x(column), clamp_y(row))
                .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);

            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()].map(f32::from)
        };
        let (top_left, top_right) = (texel(left, top), texel(left + 1.0, top));
        let (bottom_left, bottom_right) = (texel(left, top + 1.0), texel(left + 1.0, top + 1.0));

        std::array::from_fn(|channel| {
            let upper = top_left[channel] + (top_right[channel] - top_left[channel]) * share_x;
            let lower =
                bottom_left[channel] + (bottom_right[channel] - bottom_left[channel]) * share_x;

            upper + (lower - upper) * share_y
        })
    }

    /// A simple sprite stretched over the rectangle: the window's icons drawn as shapes in the sprite's opaque box,
    /// any other sprite as its measured colour over that box.
    #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
    #[expect(clippy::too_many_lines, reason = "One shape per icon sprite")]
    pub(crate) fn draw_simple(
        &mut self,
        name: &str,
        metrics: &SpriteMetrics,
        rect: &Rect,
        color: Rgba,
        mask: Option<&Mask>,
    ) {
        let [width, height] = metrics.size.map(|size| size as f32);
        let [x, y, box_width, box_height] = metrics
            .opaque_rect
            .map_or([0.0, 0.0, width, height], |opaque| {
                opaque.map(|value| value as f32)
            });
        let shape = Rect::new(
            rect.x + rect.width * x / width,
            rect.y + rect.height * y / height,
            rect.width * box_width / width,
            rect.height * box_height / height,
        );
        let sprite_color = metrics
            .color
            .map_or(Rgba::WHITE, |[r, g, b, a]| Rgba::new(r, g, b, a));
        let color = sprite_color.multiply(color);
        let paint = Self::paint(color);
        let transform = self.transform();
        let point = |x: f32, y: f32| (shape.x + shape.width * x, shape.y + shape.height * y);
        let stroke = |width: f32| Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let mut builder = PathBuilder::new();

        match name {
            "Checkmark" => {
                for (index, (x, y)) in [(0.06, 0.55), (0.36, 0.9), (0.94, 0.1)]
                    .into_iter()
                    .enumerate()
                {
                    let (x, y) = point(x, y);

                    if index == 0 {
                        builder.move_to(x, y);
                    } else {
                        builder.line_to(x, y);
                    }
                }

                if let Some(path) = builder.finish() {
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke(shape.height * 0.17),
                        transform,
                        mask,
                    );
                }
            }
            "DropdownArrow" => {
                for (index, (x, y)) in [(0.1, 0.15), (0.5, 0.85), (0.9, 0.15)]
                    .into_iter()
                    .enumerate()
                {
                    let (x, y) = point(x, y);

                    if index == 0 {
                        builder.move_to(x, y);
                    } else {
                        builder.line_to(x, y);
                    }
                }

                if let Some(path) = builder.finish() {
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke(shape.height * 0.2),
                        transform,
                        mask,
                    );
                }
            }
            "warning" | "Icon_Warning" => {
                let corners = [point(0.5, 0.0), point(1.0, 1.0), point(0.0, 1.0)];

                builder.move_to(corners[0].0, corners[0].1);
                builder.line_to(corners[1].0, corners[1].1);
                builder.line_to(corners[2].0, corners[2].1);
                builder.close();

                let mark = Rect::new(
                    shape.x + shape.width * 0.45,
                    shape.y + shape.height * 0.32,
                    shape.width * 0.1,
                    shape.height * 0.38,
                );
                let dot = Rect::new(
                    shape.x + shape.width * 0.45,
                    shape.y + shape.height * 0.76,
                    shape.width * 0.1,
                    shape.height * 0.1,
                );

                for cut in [mark, dot] {
                    if let Some(cut) = Self::to_skia(&cut) {
                        builder.push_rect(cut);
                    }
                }

                if let Some(path) = builder.finish() {
                    self.pixmap
                        .fill_path(&path, &paint, FillRule::EvenOdd, transform, mask);
                }
            }
            _ => {
                if let Some(rect) = Self::to_skia(&shape) {
                    self.fill_rect(rect, &paint, transform, mask);
                }
            }
        }
    }
}

/// Where a sprite's fractional texture rectangle sits in the texels around it, and its size in texels: UVs map onto
/// the rectangle, not onto all the texels around it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TexelRect {
    origin: [f32; 2],
    size: [f32; 2],
}

impl TexelRect {
    pub(crate) fn new(metrics: &SpriteMetrics) -> Self {
        Self {
            origin: metrics.texture_origin(),
            size: metrics.texel_size(),
        }
    }
}
