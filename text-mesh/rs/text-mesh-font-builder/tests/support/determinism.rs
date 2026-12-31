use text_mesh_font_builder::{BuiltFont, RustSource};

pub struct Output {
    pub source: String,
    pub pngs: Vec<Vec<u8>>,
}

impl Output {
    pub fn from_font(font: &BuiltFont) -> Self {
        Self {
            source: RustSource::new(&font.asset).to_string(),
            pngs: font
                .atlases
                .iter()
                .map(|atlas| atlas.encode_png().expect("the atlas encodes"))
                .collect(),
        }
    }
}
