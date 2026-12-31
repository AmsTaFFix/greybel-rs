use std::borrow::Cow;
use std::sync::LazyLock;

use greyhack_text_mesh_assets::{AtlasFile, TERMINAL_TEXT};
use text_mesh_font::{FontAsset, FontSet};
use text_mesh_raster::{Texture, TextureTable};

use crate::text::{FontBake, FontSpec};

/// Window fonts extend the terminal fonts with Rubik. The game supplies metrics but no atlas; `fonts/bake.*` contains
/// atlases baked from the publisher's font.
pub(crate) struct WindowFontTable {
    fonts: &'static [FontAsset],
    base: FontSet,
    textures: TextureTable<'static>,
    atlases: Vec<FontAtlasImage>,
}

/// An atlas of a font of [`WindowFontTable`], one distance byte per pixel in top-to-bottom rows.
#[derive(Debug, Clone, Copy)]
pub struct FontAtlasImage {
    pub font: usize,
    pub index: u8,
    pub width: u32,
    pub height: u32,
    pub alpha: &'static [u8],
}

static FONTS: LazyLock<WindowFontTable> = LazyLock::new(WindowFontTable::build);

impl WindowFontTable {
    pub(crate) fn get() -> &'static Self {
        &FONTS
    }

    /// The fonts with `name` as the primary font; the terminal's primary font when no font has the name.
    pub(crate) fn set(&self, name: &str) -> FontSet {
        FontSet {
            fonts: Cow::Borrowed(self.fonts),
            primary: self
                .fonts
                .iter()
                .position(|font| font.name.eq_ignore_ascii_case(name))
                .unwrap_or(self.base.primary),
            ..self.base.clone()
        }
    }

    pub(crate) const fn textures(&self) -> &TextureTable<'static> {
        &self.textures
    }

    pub(crate) fn atlases(&self) -> &[FontAtlasImage] {
        &self.atlases
    }

    fn build() -> Self {
        let terminal = &TERMINAL_TEXT.font_set;
        let specs = FontSpec::read_all();
        let bake = FontBake::read_all();
        let names: Vec<String> = terminal
            .fonts
            .iter()
            .map(|font| font.name.to_string())
            .chain(specs.iter().map(|spec| spec.name.clone()))
            .collect();
        let mut fonts: Vec<FontAsset> = terminal.fonts.to_vec();
        let mut atlases = Vec::new();

        for (font, atlas) in terminal.fonts.iter().enumerate() {
            for index in 0..atlas.atlas.map_or(0, |atlas| atlas.count) {
                if let Some(file) = AtlasFile::find(&atlas.name, index) {
                    atlases.push(FontAtlasImage {
                        font,
                        index,
                        width: u32::from(file.width),
                        height: u32::from(file.height),
                        alpha: file.alpha,
                    });
                }
            }
        }

        for spec in &specs {
            let font = fonts.len();
            let bake = bake.iter().find(|(bake, _)| bake.name == spec.name);

            fonts.push(spec.asset(&names, bake.map(|(bake, _)| bake)));

            for (index, ([width, height], alpha)) in (0u8..).zip(
                bake.iter()
                    .flat_map(|(bake, pixels)| bake.atlases.iter().zip(pixels.iter())),
            ) {
                atlases.push(FontAtlasImage {
                    font,
                    index,
                    width: u32::from(*width),
                    height: u32::from(*height),
                    alpha,
                });
            }
        }

        let mut textures = TextureTable::default();
        let sheet = TERMINAL_TEXT.sprite_sheet;

        for atlas in &atlases {
            textures.set_atlas(
                atlas.font,
                atlas.index,
                Texture {
                    width: atlas.width,
                    height: atlas.height,
                    pixels: atlas.alpha,
                },
            );
        }

        textures.set_sprite_sheet(Texture {
            width: u32::from(sheet.width),
            height: u32::from(sheet.height),
            pixels: sheet.rgba,
        });

        Self {
            fonts: Box::leak(fonts.into_boxed_slice()),
            base: terminal.clone(),
            textures,
            atlases,
        }
    }
}
