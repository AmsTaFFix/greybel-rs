use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Transform};

use crate::layout::Rect;
use crate::render::WindowRaster;
use crate::style::Rgba;

impl<'a> WindowRaster<'a> {
    pub(crate) fn premultiply(color: Rgba) -> [f32; 4] {
        let alpha = f32::from(color.a);

        [
            f32::from(color.r) * alpha / 255.0,
            f32::from(color.g) * alpha / 255.0,
            f32::from(color.b) * alpha / 255.0,
            alpha,
        ]
    }

    /// The pixels whose centres are inside the rectangle and the clip, as the GPU rasterizes the quads, blended with
    /// the premultiplied colour `source` gives at each centre (in window units from the image's origin).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Pixel values are rounded within 0–255"
    )]
    pub(crate) fn blit(
        &mut self,
        rect: &Rect,
        clip: Option<&Rect>,
        source: impl Fn(f32, f32) -> [f32; 4],
    ) {
        let area = clip.map_or(*rect, |clip| rect.intersect(clip));

        if area.is_empty() {
            return;
        }

        let ratio = self.pixel_ratio;
        let first = |start: f32| Self::to_pixels((start * ratio - 0.5).max(0.0));
        let end = |stop: f32, limit: u32| Self::to_pixels((stop * ratio - 0.5).max(0.0)).min(limit);
        let (width, height) = (self.pixmap.width(), self.pixmap.height());
        let (left, right) = (first(area.x), end(area.right(), width));
        let (top, bottom) = (first(area.y), end(area.bottom(), height));
        let pixels = self.pixmap.pixels_mut();

        for row in top..bottom {
            for column in left..right {
                let x = Self::to_units(column, ratio) + 0.5 / ratio;
                let y = Self::to_units(row, ratio) + 0.5 / ratio;
                let [red, green, blue, alpha] = source(x, y);

                if alpha <= 0.0 {
                    continue;
                }

                let target = &mut pixels[(row * width + column) as usize];
                let remainder = 1.0 - alpha / 255.0;
                let blend = |source: f32, target: u8| {
                    (source + f32::from(target) * remainder)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                let alpha_out = blend(alpha, target.alpha());
                let channel = |source: f32, target: u8| blend(source, target).min(alpha_out);

                if let Some(color) = tiny_skia::PremultipliedColorU8::from_rgba(
                    channel(red, target.red()),
                    channel(green, target.green()),
                    channel(blue, target.blue()),
                    alpha_out,
                ) {
                    *target = color;
                }
            }
        }
    }

    pub(crate) fn create_mask(&self, clip: Option<&Rect>) -> Option<Mask> {
        let clip = self.shift(clip?);
        let mut mask = Mask::new(self.pixmap.width(), self.pixmap.height())?;

        if let Some(rect) = Self::to_skia(&clip) {
            mask.fill_path(
                &PathBuilder::from_rect(rect),
                FillRule::Winding,
                false,
                self.transform(),
            );
        }

        Some(mask)
    }

    /// tiny-skia's anti-aliased `fill_rect` trips over rectangles under a pixel; a path fills them.
    pub(crate) fn fill_rect(
        &mut self,
        rect: tiny_skia::Rect,
        paint: &Paint<'_>,
        transform: Transform,
        mask: Option<&Mask>,
    ) {
        self.pixmap.fill_path(
            &PathBuilder::from_rect(rect),
            paint,
            FillRule::Winding,
            transform,
            mask,
        );
    }

    pub(crate) fn to_skia(rect: &Rect) -> Option<tiny_skia::Rect> {
        tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width.max(0.0), rect.height.max(0.0))
    }

    pub(crate) fn paint(color: Rgba) -> Paint<'static> {
        let mut paint = Paint::default();

        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        paint.anti_alias = true;

        paint
    }
}
