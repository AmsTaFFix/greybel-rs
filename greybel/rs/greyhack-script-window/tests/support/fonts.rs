use std::path::PathBuf;

use greyhack_script_window::{BitmapFontSpec, FontBake, WindowFontSpec};
use greyhack_text_mesh_assets::FontFile;
use text_mesh_font_builder::{FontBuildSettings, FontBuilder};

const BITMAP_ATLAS_SIZE: u16 = 256;

/// Bakes the window's own fonts with text-mesh-font-builder from the publisher's font files: the index and the atlas
/// pixels.
pub fn bake() -> (String, Vec<u8>) {
    let mut fonts = Vec::new();
    let mut pixels = Vec::new();

    for spec in WindowFontSpec::all() {
        let file = FontFile::find(&spec.name)
            .unwrap_or_else(|| panic!("the text-mesh assets have no font file for {}", spec.name));
        let mut settings = FontBuildSettings::new(spec.name.clone(), spec.characters.clone())
            .with_sampling_size(spec.point_size, spec.padding)
            .with_atlas(spec.atlas_width, spec.atlas_height, spec.render_mode)
            .with_style(spec.style);

        if let Some(material) = spec.material {
            settings = settings.with_material(material);
        }

        let build = FontBuilder::new(file.data, settings)
            .and_then(|builder| builder.build())
            .unwrap_or_else(|error| panic!("{}: {error}", spec.name));

        for atlas in &build.atlases {
            pixels.extend_from_slice(&atlas.pixels);
        }

        fonts.push(FontBake {
            name: spec.name,
            atlases: build
                .atlases
                .iter()
                .map(|atlas| [atlas.width, atlas.height])
                .collect(),
            glyphs: build
                .asset
                .glyphs
                .iter()
                .map(|glyph| {
                    [
                        u32::from(glyph.character),
                        u32::from(glyph.rect.x),
                        u32::from(glyph.rect.y),
                        u32::from(glyph.rect.width),
                        u32::from(glyph.rect.height),
                        u32::from(glyph.rect.atlas),
                    ]
                })
                .collect(),
            metrics: Vec::new(),
        });
    }

    for spec in BitmapFontSpec::all() {
        fonts.push(bake_bitmap_font(&spec, &mut pixels));
    }

    (
        serde_json::to_string_pretty(&fonts).expect("the index serializes") + "\n",
        pixels,
    )
}

fn bake_bitmap_font(spec: &BitmapFontSpec, pixels: &mut Vec<u8>) -> FontBake {
    let file = FontFile::find(&spec.name)
        .unwrap_or_else(|| panic!("the text-mesh assets have no font file for {}", spec.name));
    let settings = FontBuildSettings::new(spec.name.clone(), spec.characters.clone())
        .with_sampling_size(spec.font_size, spec.padding)
        .with_atlas(BITMAP_ATLAS_SIZE, BITMAP_ATLAS_SIZE, spec.render_mode);
    let build = FontBuilder::new(file.data, settings)
        .and_then(|builder| builder.build())
        .unwrap_or_else(|error| panic!("{}: {error}", spec.name));

    for atlas in &build.atlases {
        pixels.extend_from_slice(&atlas.pixels);
    }

    FontBake {
        name: spec.name.clone(),
        atlases: build
            .atlases
            .iter()
            .map(|atlas| [atlas.width, atlas.height])
            .collect(),
        glyphs: build
            .asset
            .glyphs
            .iter()
            .map(|glyph| {
                [
                    u32::from(glyph.character),
                    u32::from(glyph.rect.x),
                    u32::from(glyph.rect.y),
                    u32::from(glyph.rect.width),
                    u32::from(glyph.rect.height),
                    u32::from(glyph.rect.atlas),
                ]
            })
            .collect(),
        metrics: build
            .asset
            .glyphs
            .iter()
            .map(|glyph| {
                [
                    glyph.metrics.bearing_x,
                    glyph.metrics.bearing_y,
                    glyph.metrics.advance,
                ]
            })
            .collect(),
    }
}

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fonts")
}
