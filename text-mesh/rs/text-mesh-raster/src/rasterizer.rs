use text_mesh_core::Color;
use text_mesh_font::FontSet;
use text_mesh_webgl::{Mesh, MeshMaterial, Projection, SamplePattern, SdfUniforms, Vertex};

use crate::image::RgbaImage;
use crate::program::{Fragment, SdfProgram, SpriteProgram};
use crate::sample_buffer::{Blend, SampleBuffer};
use crate::texture::TextureTable;
use crate::triangle::Triangle;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterFrame {
    pub projection: Projection,
    pub sample_count: u8,
    pub anisotropy: u8,
    pub background: Color,
}

pub struct Rasterizer<'a> {
    fonts: &'a FontSet,
    textures: &'a TextureTable<'a>,
}

enum Program<'a> {
    Sdf(SdfProgram<'a>),
    Sprite(SpriteProgram<'a>),
}

impl<'a> Rasterizer<'a> {
    const QUAD_TRIANGLES: [[usize; 3]; 2] = [[0, 1, 2], [2, 3, 0]];

    #[must_use]
    pub const fn new(fonts: &'a FontSet, textures: &'a TextureTable<'a>) -> Self {
        Self { fonts, textures }
    }

    /// A font mesh without a material reuses the previous font mesh's uniforms, as WebGL program state does.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The screen size is rounded and at least one pixel"
    )]
    pub fn draw(&self, frame: &RasterFrame, meshes: &[Mesh]) -> RgbaImage {
        let [screen_width, screen_height] = frame.projection.screen().map(|size| size.max(1.0));
        let buffer = SampleBuffer::new(
            screen_width as u32,
            screen_height as u32,
            SamplePattern::offsets(frame.sample_count).len(),
            frame.background,
        );

        self.draw_into(frame, meshes, buffer)
    }

    /// `image` must have the frame's screen size.
    #[must_use]
    pub fn draw_over(&self, frame: &RasterFrame, meshes: &[Mesh], image: &RgbaImage) -> RgbaImage {
        let buffer =
            SampleBuffer::from_image(image, SamplePattern::offsets(frame.sample_count).len());

        self.draw_into(frame, meshes, buffer)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "The buffer size is a screen size, far below f32's integer precision"
    )]
    fn draw_into(
        &self,
        frame: &RasterFrame,
        meshes: &[Mesh],
        mut buffer: SampleBuffer,
    ) -> RgbaImage {
        let projection = frame.projection;
        let [screen_width, screen_height] = [buffer.width() as f32, buffer.height() as f32];
        let pixel_scale = [
            screen_width / projection.width,
            screen_height / projection.height,
        ];
        let offsets: Vec<[f32; 2]> = SamplePattern::offsets(frame.sample_count)
            .iter()
            .map(|&[x, y]| [x * projection.pixel_ratio, y * projection.pixel_ratio])
            .collect();
        let screen_scale = [
            2.0 * screen_width / projection.width,
            2.0 * screen_height / projection.height,
        ];
        let mut uniforms: Option<SdfUniforms> = None;

        for mesh in meshes {
            let program = match mesh.material.font() {
                Some((font, atlas)) => {
                    uniforms =
                        SdfUniforms::from_mesh_material(self.fonts, mesh.material).or(uniforms);

                    let (Some(uniforms), Some(atlas)) =
                        (uniforms, self.textures.atlas(font, atlas))
                    else {
                        continue;
                    };

                    Program::Sdf(SdfProgram {
                        atlas,
                        uniforms,
                        anisotropy: f32::from(frame.anisotropy),
                        screen_scale,
                    })
                }
                None => {
                    debug_assert_eq!(mesh.material, MeshMaterial::Sprites);

                    let Some(sheet) = self.textures.sprite_sheet() else {
                        continue;
                    };

                    Program::Sprite(SpriteProgram { sheet })
                }
            };
            let vertices: Vec<&Vertex> = mesh.vertices().collect();

            for quad in vertices.as_chunks::<4>().0 {
                for corners in Self::QUAD_TRIANGLES {
                    let triangle = corners.map(|corner| quad[corner]);

                    Self::draw_triangle(&mut buffer, &program, triangle, pixel_scale, &offsets);
                }
            }
        }

        buffer.resolve()
    }

    fn draw_triangle(
        buffer: &mut SampleBuffer,
        program: &Program<'_>,
        vertices: [&Vertex; 3],
        pixel_scale: [f32; 2],
        offsets: &[[f32; 2]],
    ) {
        let vertex_offset = match program {
            Program::Sdf(sdf) => sdf.uniforms.vertex_offset,
            Program::Sprite(_) => [0.0; 2],
        };
        let points = vertices.map(|vertex| {
            [
                (vertex.position[0] + vertex_offset[0]) * pixel_scale[0],
                (vertex.position[1] + vertex_offset[1]) * pixel_scale[1],
            ]
        });
        let Some(triangle) = Triangle::new(points) else {
            return;
        };
        let Some((columns, rows)) = triangle.bounds(buffer.width(), buffer.height()) else {
            return;
        };
        let uvs = vertices.map(|vertex| vertex.uv);
        let colors = vertices.map(|vertex| {
            let Color { r, g, b, a } = vertex.color;

            [r, g, b, a].map(|channel| f32::from(channel) / 255.0)
        });
        let parameters = match program {
            Program::Sdf(sdf) => vertices.map(|vertex| sdf.vertex_parameters(vertex.scale)),
            Program::Sprite(_) => [[0.0; 4]; 3],
        };
        let [along_x, along_y] = triangle.gradients();
        let uv_gradients = [
            Triangle::interpolate(&uvs, along_x),
            Triangle::interpolate(&uvs, along_y),
        ];

        for y in rows[0]..rows[1] {
            for x in columns[0]..columns[1] {
                let centre = [x as f32 + 0.5, y as f32 + 0.5];
                let mut uv = None;

                for (layer, offset) in offsets.iter().enumerate() {
                    let Some(weights) =
                        triangle.cover([centre[0] + offset[0], centre[1] + offset[1]])
                    else {
                        continue;
                    };
                    let fragment = Fragment {
                        color: Triangle::interpolate(&colors, weights),
                        uv: *uv.get_or_insert_with(|| {
                            Triangle::interpolate(&uvs, triangle.weights(centre))
                        }),
                        uv_gradients,
                    };
                    let fragment_color = match program {
                        Program::Sdf(sdf) => sdf
                            .shade(&fragment, Triangle::interpolate(&parameters, weights))
                            .map(|color| (color, Blend::SourceOne)),
                        Program::Sprite(sprite) => {
                            Some((sprite.shade(&fragment), Blend::SourceAlpha))
                        }
                    };

                    if let Some((color, blend)) = fragment_color {
                        buffer.blend(layer, x, y, color, blend);
                    }
                }
            }
        }
    }
}
