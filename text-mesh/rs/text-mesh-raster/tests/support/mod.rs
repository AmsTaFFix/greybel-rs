use text_mesh_core::Color;
use text_mesh_raster::{RasterFrame, Rasterizer, RgbaImage, Texture, TextureTable};
use text_mesh_webgl::{Mesh, MeshMaterial, Projection, Vertex};

pub const BACKGROUND: Color = Color::new(0, 0, 0, 255);

pub fn create_sprite_quads(quads: &[[f32; 4]], color: Color) -> Mesh {
    let mut mesh = Mesh {
        material: MeshMaterial::Sprites,
        glyphs: Vec::new(),
        decorations: Vec::new(),
    };

    for &[left, top, right, bottom] in quads {
        for (position, uv) in [
            ([left, bottom], [0.0, 0.0]),
            ([left, top], [0.0, 1.0]),
            ([right, top], [1.0, 1.0]),
            ([right, bottom], [1.0, 0.0]),
        ] {
            mesh.glyphs.push(Vertex {
                position,
                uv,
                scale: 1.0,
                color,
            });
        }
    }

    mesh
}

pub fn create_solid_quads(quads: &[[f32; 4]], color: Color) -> Mesh {
    let mut mesh = create_sprite_quads(quads, color);

    for vertex in &mut mesh.glyphs {
        vertex.uv = [0.75, 0.25];
    }

    mesh
}

const SHEET: [u8; 16] = [
    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
];

pub fn draw(width: f32, height: f32, sample_count: u8, meshes: &[Mesh]) -> RgbaImage {
    let fonts = &text_mesh_test_support::setup().fonts;
    let textures = create_textures();

    Rasterizer::new(fonts, &textures).draw(&create_frame(width, height, sample_count), meshes)
}

pub fn draw_over(image: &RgbaImage, sample_count: u8, meshes: &[Mesh]) -> RgbaImage {
    let fonts = &text_mesh_test_support::setup().fonts;
    let textures = create_textures();
    let frame = create_frame(image.width as f32, image.height as f32, sample_count);

    Rasterizer::new(fonts, &textures).draw_over(&frame, meshes, image)
}

fn create_textures() -> TextureTable<'static> {
    let mut textures = TextureTable::default();

    textures.set_sprite_sheet(Texture {
        width: 2,
        height: 2,
        pixels: &SHEET,
    });

    textures
}

fn create_frame(width: f32, height: f32, sample_count: u8) -> RasterFrame {
    RasterFrame {
        projection: Projection {
            width,
            height,
            pixel_ratio: 1.0,
        },
        sample_count,
        anisotropy: 1,
        background: BACKGROUND,
    }
}

pub fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * image.width + x) * 4) as usize;

    image.rgba[offset..offset + 4]
        .try_into()
        .expect("four channels")
}
