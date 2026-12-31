use std::io::Read;

use serde::{Deserialize, Serialize};

/// The atlases baked for the window's own fonts: TextMesh Pro's distance fields and legacy fonts' bitmaps
/// (`fonts/bake.json` and its pixels, deflated, in `fonts/bake.bin`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontBake {
    pub name: String,
    /// Each atlas's width and height.
    pub atlases: Vec<[u16; 2]>,
    /// Each character's rectangle: unicode, x, y, width, height, atlas.
    pub glyphs: Vec<[u32; 6]>,
    /// A bitmap font's glyph metrics in pixels, in the order of `glyphs`: the outline's left and top edges from the
    /// origin, and the advance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics: Vec<[f32; 3]>,
}

impl FontBake {
    const INDEX: &str = include_str!("../../fonts/bake.json");
    const PIXELS: &[u8] = include_bytes!("../../fonts/bake.bin");

    pub(crate) fn read_all() -> Vec<(Self, Vec<&'static [u8]>)> {
        let fonts: Vec<Self> =
            serde_json::from_str(Self::INDEX).expect("fonts/bake.json lists fonts");
        let mut pixels = Vec::new();

        flate2::read::DeflateDecoder::new(Self::PIXELS)
            .read_to_end(&mut pixels)
            .expect("fonts/bake.bin is deflated");

        let pixels: &'static [u8] = Box::leak(pixels.into_boxed_slice());
        let mut offset = 0;

        fonts
            .into_iter()
            .map(|font| {
                let atlases = font
                    .atlases
                    .iter()
                    .map(|[width, height]| {
                        let size = usize::from(*width) * usize::from(*height);
                        let atlas = &pixels[offset..offset + size];

                        offset += size;

                        atlas
                    })
                    .collect();

                (font, atlases)
            })
            .collect()
    }
}
