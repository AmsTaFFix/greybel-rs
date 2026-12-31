use std::collections::HashMap;

use text_mesh_raster::RgbaImage;
use tiny_skia::{Pixmap, Transform};

use crate::layout::Rect;
use crate::render::{DisplayItem, DisplayList, TexelRect, TextRun};
use crate::style::{Appearance, Rgba};

/// A display list drawn in software: images with tiny-skia (sliced sprites from their measurements), texts with
/// text-mesh's rasterizer over them, as the terminal's screenshots are drawn. The image covers the list's `bounds`.
pub struct WindowRaster<'a> {
    pub(crate) appearance: &'a Appearance,
    pub(crate) pixel_ratio: f32,
    origin: [f32; 2],
    pub(crate) pixmap: Pixmap,
    pub(crate) tint_cache: HashMap<(String, Rgba), Pixmap>,
}

impl<'a> WindowRaster<'a> {
    /// `TerminalView`'s multisampling and anisotropy.
    pub(crate) const ANISOTROPY: u8 = 16;
    pub(crate) const SAMPLE_COUNT: u8 = 2;

    /// The list's bounds at `pixel_ratio` device pixels per window unit; where nothing is drawn is transparent.
    #[must_use]
    pub fn draw(list: &DisplayList, appearance: &'a Appearance, pixel_ratio: f32) -> RgbaImage {
        let pixel_ratio = if pixel_ratio.is_finite() && pixel_ratio > 0.0 {
            pixel_ratio
        } else {
            1.0
        };
        let [width, height] = [list.bounds.width, list.bounds.height]
            .map(|size| Self::to_pixels(size * pixel_ratio).max(1));
        let mut raster = Self {
            appearance,
            pixel_ratio,
            origin: [list.bounds.x, list.bounds.y],
            pixmap: Pixmap::new(width, height).expect("a window has a size"),
            tint_cache: HashMap::new(),
        };
        let mut run: Option<TextRun> = None;
        let engine = appearance.text();

        for item in &list.items {
            if let DisplayItem::Text {
                rect,
                text,
                style,
                clip,
            } = item
            {
                if style.bitmap_font.is_some() {
                    if let Some(previous) = run.take() {
                        raster.draw_text(&previous);
                    }

                    if raster.draw_bitmap_text(rect, text, style, clip.as_ref()) {
                        continue;
                    }
                }

                let placement = engine.place(text, style, rect);
                let meshes = engine.meshes(&placement, [-raster.origin[0], -raster.origin[1]]);
                let clip = clip.map(|clip| raster.shift(&clip));

                match &mut run {
                    Some(current) if current.clip == clip => current.meshes.extend(meshes),
                    _ => {
                        if let Some(previous) = run.take() {
                            raster.draw_text(&previous);
                        }

                        run = Some(TextRun { clip, meshes });
                    }
                }

                continue;
            }

            if let Some(previous) = run.take() {
                raster.draw_text(&previous);
            }

            raster.draw_image(item);
        }

        if let Some(previous) = run.take() {
            raster.draw_text(&previous);
        }

        raster.finish()
    }

    pub(crate) fn shift(&self, rect: &Rect) -> Rect {
        rect.offset(-self.origin[0], -self.origin[1])
    }

    pub(crate) fn transform(&self) -> Transform {
        Transform::from_scale(self.pixel_ratio, self.pixel_ratio)
    }

    fn draw_image(&mut self, item: &DisplayItem) {
        match item {
            DisplayItem::Fill { rect, color, clip } => {
                let rect = self.shift(rect);
                let clip = clip.map(|clip| self.shift(&clip));
                let source = Self::premultiply(*color);

                self.blit(&rect, clip.as_ref(), |_, _| source);
            }
            DisplayItem::Sprite {
                rect,
                sprite,
                is_slice,
                padding,
                border,
                has_fill_center,
                color,
                clip,
            } => {
                let setup = self.appearance.setup();
                let Some(metrics) = setup.sprites.get(sprite) else {
                    return;
                };
                let rect = self.shift(rect);
                let mask = self.create_mask(clip.as_ref());

                if *is_slice && let Some(image) = self.tint(sprite, metrics, *color) {
                    let clip = clip.map(|clip| self.shift(&clip));

                    self.draw_nine_slice(
                        &image,
                        metrics,
                        &rect,
                        padding,
                        border,
                        *has_fill_center,
                        clip.as_ref(),
                        TexelRect::new(metrics),
                    );
                } else {
                    // `Image.GetDrawingDimensions`: a simple sprite's quad omits its trimmed margins.
                    let [left, bottom, right, top] = metrics.padding();
                    #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
                    let [width, height] = metrics
                        .rect
                        .unwrap_or_else(|| metrics.size.map(|size| size as f32));
                    let quad = Rect::new(
                        rect.x + rect.width * left / width,
                        rect.y + rect.height * top / height,
                        rect.width * (width - left - right) / width,
                        rect.height * (height - top - bottom) / height,
                    );

                    self.draw_simple(sprite, metrics, &quad, *color, mask.as_ref());
                }
            }
            DisplayItem::Text { .. } => {}
        }
    }

    fn finish(self) -> RgbaImage {
        let rgba = self
            .pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();

                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect();

        RgbaImage {
            width: self.pixmap.width(),
            height: self.pixmap.height(),
            rgba,
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Window sizes in pixels are far below f32's integer precision"
    )]
    pub(crate) fn to_units(pixels: u32, pixel_ratio: f32) -> f32 {
        pixels as f32 / pixel_ratio
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Window sizes in pixels are small and positive"
    )]
    pub(crate) fn to_pixels(size: f32) -> u32 {
        size.max(0.0).ceil() as u32
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Window sizes in pixels are small and positive"
    )]
    pub(crate) fn to_pixels_floor(size: f32) -> u32 {
        size.max(0.0).floor() as u32
    }
}

impl crate::model::ScriptWindow {
    /// The window drawn by [`WindowRaster`], with its glow: the dialog's top left corner is at `-bounds.x`,
    /// `-bounds.y` of the image.
    #[must_use]
    pub fn draw(&self, pixel_ratio: f32) -> RgbaImage {
        WindowRaster::draw(&self.display_list(), &self.appearance, pixel_ratio)
    }
}
