use std::sync::Arc;

use greybel_terminal_extension::{
    Area, FrameImage, ObjectContent, RegionLayout, Rgba, SceneCamera, SceneFrame, SceneKind,
    SceneObject,
};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PremultipliedColorU8,
    Rect, Shader, SpreadMode, Transform,
};

use crate::{LevelRender, ShapeGeometry, TextRaster};

/// Draws a [`SceneFrame`] as the message hook's `SceneView` does in the game: a `Flat` scene's camera-layer objects in
/// their order through its camera, each scene pixel whose center is inside an object's triangles taking the object's
/// color, textures sampled at the nearest texel, colors multiplied by the tint and blended by their alpha, then the
/// flash; a `Level` or `Space` scene's view through [`LevelRender`]. Then the screen layer as camera-layer objects seen
/// by a camera at the scene's center.
pub struct SceneRender;

struct ObjectDraw<'a> {
    pixmap: &'a mut Pixmap,
    transform: Transform,
    tint: Rgba,
}

impl SceneRender {
    /// Moves objects up and left by 1/4096 pixel, less than the 1/256 steps programs place objects in, so a pixel
    /// center on a left or top edge is inside and one on a right or bottom edge outside, as the GPU's top-left fill
    /// rule decides.
    const EDGE_OFFSET: f64 = 1.0 / 4096.0;

    #[must_use]
    pub fn pixels(frame: &SceneFrame) -> Arc<[Rgba]> {
        frame.pixels(Self::render)
    }

    #[must_use]
    pub fn render(frame: &SceneFrame) -> Vec<Rgba> {
        let Some(mut pixmap) = Pixmap::new(frame.area.width, frame.area.height) else {
            return Vec::new();
        };
        let screen_camera = SceneCamera {
            x: f64::from(frame.area.width) / 2.0,
            y: f64::from(frame.area.height) / 2.0,
            zoom: 1.0,
        };

        if frame.kind == SceneKind::Flat {
            let background = frame.background;

            pixmap.fill(tiny_skia::Color::from_rgba8(
                background.r,
                background.g,
                background.b,
                u8::MAX,
            ));
            Self::draw_layer(frame, &mut pixmap, false, frame.camera);
            Self::draw_flash(frame.level.flash, &mut pixmap);
        } else {
            let view = LevelRender::new(frame).render();

            if !frame
                .objects
                .iter()
                .any(|entry| entry.object.content.is_flat())
            {
                return view;
            }

            for (pixel, color) in pixmap.pixels_mut().iter_mut().zip(view) {
                *pixel = PremultipliedColorU8::from_rgba(color.r, color.g, color.b, u8::MAX)
                    .unwrap_or(PremultipliedColorU8::TRANSPARENT);
            }
        }

        Self::draw_layer(frame, &mut pixmap, true, screen_camera);

        pixmap
            .pixels()
            .iter()
            .map(|pixel| {
                let color = pixel.demultiply();

                Rgba {
                    r: color.red(),
                    g: color.green(),
                    b: color.blue(),
                    a: color.alpha(),
                }
            })
            .collect()
    }

    /// Composites the scene into an RGBA terminal image; `pixel_ratio` is image pixels per UI pixel.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Image coordinates are clamped to the image before conversion"
    )]
    pub fn compose(
        layout: &RegionLayout,
        rgba: &mut [u8],
        width: u32,
        height: u32,
        pixel_ratio: f32,
    ) {
        let Some(frame) = &layout.scene else {
            return;
        };
        let pixels = Self::pixels(frame);
        let region = layout.region_for(width as f32 / pixel_ratio, height as f32 / pixel_ratio);
        let region_top = region.y * pixel_ratio;
        let region_bottom = region_top + region.height * pixel_ratio;
        let pixel_size = frame.scale * pixel_ratio;
        let area = frame.area;
        let left = area.x as f32 * pixel_ratio;
        let top = region_top + area.y as f32 * pixel_ratio;
        let right = (left + area.width as f32 * pixel_size).min(width as f32);
        let bottom = (top + area.height as f32 * pixel_size).min(region_bottom);

        // The pixels whose centers are inside, as the GPU fills the region's quad.
        let first_center = |edge: f32| (edge - 0.5).ceil().max(0.0) as u32;

        for y in first_center(top.max(region_top))..first_center(bottom) {
            let row = (((y as f32 + 0.5 - top) / pixel_size) as u32).min(area.height - 1);

            for x in first_center(left)..first_center(right) {
                let column = (((x as f32 + 0.5 - left) / pixel_size) as u32).min(area.width - 1);
                let color = pixels[row as usize * area.width as usize + column as usize];
                let offset = (y as usize * width as usize + x as usize) * 4;

                rgba[offset..offset + 4].copy_from_slice(&[color.r, color.g, color.b, color.a]);
            }
        }
    }

    fn draw_layer(frame: &SceneFrame, pixmap: &mut Pixmap, is_screen: bool, camera: SceneCamera) {
        for entry in &frame.objects {
            let object = &entry.object;

            if (object.is_screen || frame.kind != SceneKind::Flat) != is_screen {
                continue;
            }

            let camera = if is_screen {
                camera
            } else {
                Self::scroll_camera(frame, camera, object)
            };
            let mut draw = ObjectDraw {
                pixmap: &mut *pixmap,
                transform: Self::create_transform(frame, camera, object),
                tint: object.tint,
            };

            draw.draw(frame, &object.content);
        }
    }

    /// The camera that shows a camera-layer object moved by its scroll factors times the camera's movement from the
    /// scene's center, at the camera's zoom.
    fn scroll_camera(frame: &SceneFrame, camera: SceneCamera, object: &SceneObject) -> SceneCamera {
        let scroll = object.scroll;
        let center_x = f64::from(frame.area.width) / 2.0;
        let center_y = f64::from(frame.area.height) / 2.0;

        SceneCamera {
            x: center_x + (camera.x - center_x) * scroll.x,
            y: center_y + (camera.y - center_y) * scroll.y,
            zoom: camera.zoom,
        }
    }

    /// Blends the flash over the opaque camera layer as [`LevelRender`] blends it over a level's view.
    fn draw_flash(flash: Rgba, pixmap: &mut Pixmap) {
        if flash.a == 0 {
            return;
        }

        for pixel in pixmap.pixels_mut() {
            let color = LevelRender::blend(
                flash,
                Rgba {
                    r: pixel.red(),
                    g: pixel.green(),
                    b: pixel.blue(),
                    a: u8::MAX,
                },
            );

            *pixel = PremultipliedColorU8::from_rgba(color.r, color.g, color.b, u8::MAX)
                .unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Transforms are f32 in tiny-skia"
    )]
    fn create_transform(
        frame: &SceneFrame,
        camera: SceneCamera,
        object: &SceneObject,
    ) -> Transform {
        let placement = object.placement;
        let angle = placement.rotation * (std::f64::consts::PI / 180.0);
        let (sin, cos) = angle.sin_cos();
        let zoom = camera.zoom;
        let scale_x = placement.scale_x * zoom;
        let scale_y = placement.scale_y * zoom;
        let image_pivot = match &object.content {
            ObjectContent::Sprite { image, .. } => {
                frame.images.get(image).and_then(|image| image.pivot)
            }
            _ => None,
        };
        let pivot = object.content.pivot(image_pivot);
        let [pivot_x, pivot_y] = [pivot.x, pivot.y];
        let [a, b, c, d] = [cos * scale_x, sin * scale_x, -sin * scale_y, cos * scale_y];
        let translate_x = (placement.x - camera.x) * zoom + f64::from(frame.area.width) / 2.0
            - (a * pivot_x + c * pivot_y);
        let translate_y = (placement.y - camera.y) * zoom + f64::from(frame.area.height) / 2.0
            - (b * pivot_x + d * pivot_y);

        Transform::from_row(
            a as f32,
            b as f32,
            c as f32,
            d as f32,
            (translate_x - Self::EDGE_OFFSET) as f32,
            (translate_y - Self::EDGE_OFFSET) as f32,
        )
    }

    fn multiply(color: Rgba, tint: Rgba) -> Rgba {
        Rgba {
            r: Self::scale(color.r, tint.r),
            g: Self::scale(color.g, tint.g),
            b: Self::scale(color.b, tint.b),
            a: Self::scale(color.a, tint.a),
        }
    }

    fn scale(value: u8, factor: u8) -> u8 {
        u8::try_from((u16::from(value) * u16::from(factor) + 127) / 255).unwrap_or(u8::MAX)
    }

    fn create_paint(color: Rgba) -> Paint<'static> {
        Paint {
            shader: Shader::SolidColor(tiny_skia::Color::from_rgba8(
                color.r, color.g, color.b, color.a,
            )),
            blend_mode: BlendMode::SourceOver,
            anti_alias: false,
            force_hq_pipeline: true,
        }
    }
}

impl ObjectDraw<'_> {
    fn draw(&mut self, frame: &SceneFrame, content: &ObjectContent) {
        match content {
            ObjectContent::Sprite { image, source, .. } => {
                if let Some(image) = frame.images.get(image) {
                    self.draw_image(
                        image,
                        *source,
                        Area {
                            x: 0,
                            y: 0,
                            width: source.width,
                            height: source.height,
                        },
                    );
                }
            }
            ObjectContent::Shape {
                points,
                fill,
                outline,
                outline_width,
            } => self.draw_shape(points, *fill, *outline, *outline_width),
            ObjectContent::Segment {
                start,
                end,
                color,
                width,
            } => {
                self.fill_polygon(
                    &ShapeGeometry::create_segment(*start, *end, *width),
                    None,
                    *color,
                );
            }
            ObjectContent::Text {
                text,
                size,
                color,
                is_sharp,
            } => self.draw_text(text, *size, *color, *is_sharp),
            ObjectContent::Tilemap {
                image,
                tile_width,
                tile_height,
                columns,
                tiles,
                ..
            } => {
                if let Some(image) = frame.images.get(image) {
                    self.draw_tiles(image, *tile_width, *tile_height, *columns, tiles);
                }
            }
            ObjectContent::Wall { .. }
            | ObjectContent::Plane { .. }
            | ObjectContent::Billboard { .. }
            | ObjectContent::Mesh { .. }
            | ObjectContent::Background { .. } => {}
        }
    }

    fn draw_shape(
        &mut self,
        points: &[greybel_terminal_extension::Point],
        fill: Rgba,
        outline: Rgba,
        width: f64,
    ) {
        let polygon = ShapeGeometry::create_polygon(points);

        if polygon.len() < 3 {
            return;
        }

        if width == 0.0 {
            self.fill_polygon(&polygon, None, fill);

            return;
        }

        match ShapeGeometry::inset(&polygon, width) {
            Some(inner) => {
                self.fill_polygon(&inner, None, fill);
                self.fill_polygon(&polygon, Some(&inner), outline);
            }
            None => self.fill_polygon(&polygon, None, outline),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Paths are f32 in tiny-skia"
    )]
    fn fill_polygon(&mut self, polygon: &[[f64; 2]], hole: Option<&[[f64; 2]]>, color: Rgba) {
        let color = SceneRender::multiply(color, self.tint);

        if color.a == 0 {
            return;
        }

        let mut builder = PathBuilder::new();

        for ring in std::iter::once(polygon).chain(hole) {
            for (index, &[x, y]) in ring.iter().enumerate() {
                let [x, y] = [x as f32, y as f32];

                if index == 0 {
                    builder.move_to(x, y);
                } else {
                    builder.line_to(x, y);
                }
            }

            builder.close();
        }

        if let Some(path) = builder.finish() {
            self.pixmap.fill_path(
                &path,
                &SceneRender::create_paint(color),
                FillRule::EvenOdd,
                self.transform,
                None,
            );
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Image coordinates are at most 1024 pixels and tile maps at most 262,144"
    )]
    fn draw_image(&mut self, image: &FrameImage, source: Area, target: Area) {
        let Some(texture) = self.create_texture(image, source) else {
            return;
        };
        let Some(rect) = Rect::from_xywh(
            target.x as f32,
            target.y as f32,
            target.width as f32,
            target.height as f32,
        ) else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                texture.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Nearest,
                1.0,
                Transform::from_translate(target.x as f32, target.y as f32),
            ),
            blend_mode: BlendMode::SourceOver,
            anti_alias: false,
            force_hq_pipeline: true,
        };

        self.pixmap.fill_rect(rect, &paint, self.transform, None);
    }

    fn draw_tiles(
        &mut self,
        image: &FrameImage,
        tile_width: u32,
        tile_height: u32,
        columns: u32,
        tiles: &[u16],
    ) {
        let per_row = image.width / tile_width;
        let count = per_row * (image.height / tile_height);

        for (index, &tile) in (0_u32..).zip(tiles) {
            if tile == 0 || u32::from(tile) > count {
                continue;
            }

            let cell = u32::from(tile) - 1;
            let source = Area {
                x: i32::try_from(cell % per_row * tile_width).unwrap_or(i32::MAX),
                y: i32::try_from(cell / per_row * tile_height).unwrap_or(i32::MAX),
                width: tile_width,
                height: tile_height,
            };
            let target = Area {
                x: i32::try_from(index % columns * tile_width).unwrap_or(i32::MAX),
                y: i32::try_from(index / columns * tile_height).unwrap_or(i32::MAX),
                width: tile_width,
                height: tile_height,
            };

            self.draw_image(image, source, target);
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "A text image is at most a few thousand pixels wide"
    )]
    fn draw_text(&mut self, text: &str, size: u32, color: Rgba, is_sharp: bool) {
        let Some(image) = TextRaster::draw(text, size, is_sharp) else {
            return;
        };
        let Some(mut texture) = Pixmap::new(image.width, image.height) else {
            return;
        };
        let color = SceneRender::multiply(color, self.tint);

        for (pixel, &coverage) in texture.pixels_mut().iter_mut().zip(&image.coverage) {
            let alpha = SceneRender::scale(coverage, color.a);

            *pixel = PremultipliedColorU8::from_rgba(
                SceneRender::scale(color.r, alpha),
                SceneRender::scale(color.g, alpha),
                SceneRender::scale(color.b, alpha),
                alpha,
            )
            .unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }

        let Some(rect) = Rect::from_xywh(0.0, 0.0, image.width as f32, image.height as f32) else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                texture.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Nearest,
                1.0,
                Transform::identity(),
            ),
            blend_mode: BlendMode::SourceOver,
            anti_alias: false,
            force_hq_pipeline: true,
        };

        self.pixmap.fill_rect(rect, &paint, self.transform, None);
    }

    fn create_texture(&self, image: &FrameImage, source: Area) -> Option<Pixmap> {
        let mut texture = Pixmap::new(source.width, source.height)?;
        let x = usize::try_from(source.x).ok()?;
        let y = usize::try_from(source.y).ok()?;
        let width = source.width as usize;

        for (index, pixel) in texture.pixels_mut().iter_mut().enumerate() {
            let color = image
                .colors
                .get((y + index / width) * image.width as usize + x + index % width)?;
            let color = SceneRender::multiply(*color, self.tint);

            *pixel =
                tiny_skia::ColorU8::from_rgba(color.r, color.g, color.b, color.a).premultiply();
        }

        Some(texture)
    }
}
