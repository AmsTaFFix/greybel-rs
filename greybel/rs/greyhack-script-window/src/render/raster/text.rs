use text_mesh_raster::{RasterFrame, Rasterizer, RgbaImage};
use text_mesh_webgl::{Mesh, Projection};

use crate::layout::Rect;
use crate::render::WindowRaster;

/// A run of texts with one clip, drawn in one pass.
pub(crate) struct TextRun {
    pub(crate) clip: Option<Rect>,
    pub(crate) meshes: Vec<Mesh>,
}

impl<'a> WindowRaster<'a> {
    pub(crate) fn draw_text(&mut self, run: &TextRun) {
        if run.meshes.is_empty() {
            return;
        }

        let (width, height) = (self.pixmap.width(), self.pixmap.height());
        let pixel_ratio = self.pixel_ratio;
        let full = Rect::new(
            0.0,
            0.0,
            Self::to_units(width, pixel_ratio),
            Self::to_units(height, pixel_ratio),
        );
        let clip = run.clip.map_or(full, |clip| clip.intersect(&full));
        let left = Self::to_pixels_floor(clip.x * pixel_ratio).min(width);
        let top = Self::to_pixels_floor(clip.y * pixel_ratio).min(height);
        let right = Self::to_pixels(clip.right() * pixel_ratio).min(width);
        let bottom = Self::to_pixels(clip.bottom() * pixel_ratio).min(height);

        if right <= left || bottom <= top {
            return;
        }

        let region = self.read_region(left, top, right - left, bottom - top);
        let origin = [
            Self::to_units(left, pixel_ratio),
            Self::to_units(top, pixel_ratio),
        ];
        let meshes: Vec<Mesh> = run
            .meshes
            .iter()
            .map(|mesh| Self::move_mesh(mesh, [-origin[0], -origin[1]]))
            .collect();
        let frame = RasterFrame {
            projection: Projection {
                width: Self::to_units(region.width, pixel_ratio),
                height: Self::to_units(region.height, pixel_ratio),
                pixel_ratio,
            },
            sample_count: Self::SAMPLE_COUNT,
            anisotropy: Self::ANISOTROPY,
            background: text_mesh_core::Color::BLACK,
        };
        let fonts = self.appearance.text().font_set("");
        let result = Rasterizer::new(&fonts, self.appearance.text().textures())
            .draw_over(&frame, &meshes, &region);

        self.write_region(left, top, &result, run.clip);
    }

    fn move_mesh(mesh: &Mesh, offset: [f32; 2]) -> Mesh {
        let mut mesh = mesh.clone();

        for vertex in mesh.glyphs.iter_mut().chain(mesh.decorations.iter_mut()) {
            vertex.position[0] += offset[0];
            vertex.position[1] += offset[1];
        }

        mesh
    }

    fn read_region(&self, left: u32, top: u32, width: u32, height: u32) -> RgbaImage {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for y in top..top + height {
            for x in left..left + width {
                let pixel = self
                    .pixmap
                    .pixel(x, y)
                    .expect("the region is inside the pixmap");
                let color = pixel.demultiply();

                rgba.extend([color.red(), color.green(), color.blue(), color.alpha()]);
            }
        }

        RgbaImage {
            width,
            height,
            rgba,
        }
    }

    /// Writes the result back inside the clip, retaining each pixel's alpha.
    fn write_region(&mut self, left: u32, top: u32, result: &RgbaImage, clip: Option<Rect>) {
        let width = self.pixmap.width();
        let pixel_ratio = self.pixel_ratio;
        let pixels = self.pixmap.pixels_mut();

        for y in 0..result.height {
            for x in 0..result.width {
                let index = ((y * result.width + x) * 4) as usize;

                if let Some(clip) = clip {
                    let centre = [
                        Self::to_units(left + x, pixel_ratio) + 0.5 / pixel_ratio,
                        Self::to_units(top + y, pixel_ratio) + 0.5 / pixel_ratio,
                    ];

                    if !clip.contains(centre) {
                        continue;
                    }
                }

                let target = &mut pixels[((top + y) * width + left + x) as usize];
                let alpha = target.alpha();
                let rgba = &result.rgba[index..index + 4];
                let premultiply = |channel: u8| {
                    u8::try_from((u16::from(channel) * u16::from(alpha) + 127) / 255)
                        .unwrap_or(u8::MAX)
                };

                if let Some(color) = tiny_skia::PremultipliedColorU8::from_rgba(
                    premultiply(rgba[0]),
                    premultiply(rgba[1]),
                    premultiply(rgba[2]),
                    alpha,
                ) {
                    *target = color;
                }
            }
        }
    }
}
