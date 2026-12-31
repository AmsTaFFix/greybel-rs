use std::sync::LazyLock;

use greyhack_text_mesh_assets::{AtlasFile, TERMINAL_TEXT, TEXT_ASSETS};
use text_mesh_core::{Color, TextComponent};
use text_mesh_layout::{TextLayout, TextSettings};
use text_mesh_raster::{RasterFrame, Rasterizer, RgbaImage, Texture, TextureTable};
use text_mesh_webgl::{MeshBuilder, Projection, SpriteSheet};

pub struct TerminalTextureTable;

/// Texts in the terminal's font, as a new TextMesh Pro text draws them: without markup, word wrapping or the terminal's
/// line spacing, so each line is one line height of the font below the previous one.
pub struct TextRaster;

/// How much of each pixel a text covers, 0 to 255, row by row.
pub struct TextCoverage {
    pub width: u32,
    pub height: u32,
    pub coverage: Vec<u8>,
}

static TEXTURES: LazyLock<TextureTable<'static>> = LazyLock::new(|| {
    let mut textures = TextureTable::default();

    for (font, asset) in TERMINAL_TEXT.font_set.fonts.iter().enumerate() {
        for index in 0..asset.atlas.map_or(0, |atlas| atlas.count) {
            if let Some(file) = AtlasFile::find(&asset.name, index) {
                textures.set_atlas(
                    font,
                    index,
                    Texture {
                        width: u32::from(file.width),
                        height: u32::from(file.height),
                        pixels: file.alpha,
                    },
                );
            }
        }
    }

    let sheet = TERMINAL_TEXT.sprite_sheet;

    textures.set_sprite_sheet(Texture {
        width: u32::from(sheet.width),
        height: u32::from(sheet.height),
        pixels: sheet.rgba,
    });

    textures
});

impl TerminalTextureTable {
    #[must_use]
    pub fn table() -> &'static TextureTable<'static> {
        &TEXTURES
    }
}

impl TextRaster {
    /// Wide enough that a text of 256 characters of 128 pixels stays on one line.
    const LINE_WIDTH: f32 = 1_000_000.0;
    const SHARP_THRESHOLD: u8 = 128;

    /// `text` `size` pixels high with its first line's top left at the coverage's top left. The text is drawn white
    /// over black, so a pixel's red channel is its coverage; `is_sharp` covers a pixel in full where that coverage
    /// is at least half, else not at all.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Text sizes are at most 128 pixels and texts at most 256 characters"
    )]
    pub fn draw(text: &str, size: u32, is_sharp: bool) -> Option<TextCoverage> {
        let size = size as f32;
        let color = Color {
            r: u8::MAX,
            g: u8::MAX,
            b: u8::MAX,
            a: u8::MAX,
        };
        let settings = TextSettings {
            font_size: size,
            word_wrapping: false,
            line_spacing: 0.0,
            ..TERMINAL_TEXT.settings
        };
        let component = TextComponent::new(color, size, &TEXT_ASSETS);
        let rich_text = component.parse(&format!("<noparse>{text}</noparse>"));
        let text_layout = TextLayout::new(&TERMINAL_TEXT.font_set, &TEXT_ASSETS, &settings);
        let (layout, geometry) = text_layout.layout_with_geometry(
            &rich_text,
            Self::LINE_WIDTH,
            text_layout.preferred_height(&rich_text, Self::LINE_WIDTH),
        );
        let width = geometry
            .elements
            .iter()
            .map(|element| element.quad.top_right.x.max(element.quad.bottom_right.x))
            .fold(0.0_f32, f32::max)
            .ceil();
        let height = layout.preferred_height.ceil();

        if width < 1.0 || height < 1.0 {
            return None;
        }

        let sprites = SpriteSheet::from_asset(&TERMINAL_TEXT.font_set.sprites).unwrap_or_default();
        let meshes = MeshBuilder::new(&TERMINAL_TEXT.font_set, &sprites, color).build(
            &layout,
            &geometry,
            [0.0, 0.0],
        );
        let frame = RasterFrame {
            projection: Projection {
                width,
                height,
                pixel_ratio: 1.0,
            },
            sample_count: 1,
            anisotropy: 1,
            background: Color {
                r: 0,
                g: 0,
                b: 0,
                a: u8::MAX,
            },
        };
        let image: RgbaImage =
            Rasterizer::new(&TERMINAL_TEXT.font_set, &TEXTURES).draw(&frame, &meshes);

        Some(TextCoverage {
            width: width as u32,
            height: height as u32,
            coverage: image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| match pixel[0] {
                    coverage if !is_sharp => coverage,
                    coverage if coverage >= Self::SHARP_THRESHOLD => u8::MAX,
                    _ => 0,
                })
                .collect(),
        })
    }
}
