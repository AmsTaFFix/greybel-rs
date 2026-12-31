use std::collections::BTreeSet;

use greyhack_text_mesh_assets::FontFile;
use serde::Deserialize;
use text_mesh_font::RenderMode;

use crate::style::WindowSetup;
use crate::text::WindowFontSpec;

/// A legacy Unity `Font` of the window, the dynamic font a legacy `Text` draws with: FreeType renders its glyphs as
/// coverage bitmaps at the text's pixel size, and the text lays them out on integer-pixel advances from the font's line
/// metrics. text-mesh-font-builder bakes the bitmaps at `font_size` with the font's rendering mode.
#[derive(Debug, Clone, PartialEq)]
pub struct BitmapFontSpec {
    pub name: String,
    pub font_size: u16,
    /// `characterPadding`: empty pixels around each bitmap in the font texture.
    pub padding: u16,
    pub render_mode: RenderMode,
    /// The characters of the TextMesh Pro fonts made from the same font file.
    pub characters: Vec<char>,
    pub line_spacing: f32,
    pub ascent: f32,
    pub descent: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyFontEntry {
    kind: String,
    font_size: u16,
    line_spacing: f32,
    ascent: f32,
    descent: f32,
    #[serde(default)]
    character_padding: u16,
    #[serde(default)]
    font_rendering_mode: u32,
}

impl BitmapFontSpec {
    /// `FontRenderingMode`: `Smooth`, `HintedSmooth`, `HintedRaster` and `OSDefault`.
    const RENDER_MODES: [RenderMode; 4] = [
        RenderMode::Smooth,
        RenderMode::HintedSmooth,
        RenderMode::HintedRaster,
        RenderMode::HintedSmooth,
    ];

    /// The legacy fonts of `script-window.json` with a font file in the text-mesh assets.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let window_fonts = WindowFontSpec::all();

        WindowSetup::game()
            .fonts
            .iter()
            .filter_map(|(name, value)| {
                let entry = LegacyFontEntry::deserialize(value).ok()?;
                let file = FontFile::find(name)?;

                (entry.kind == "Font").then(|| {
                    let characters: BTreeSet<char> = window_fonts
                        .iter()
                        .filter(|font| {
                            FontFile::find(&font.name)
                                .is_some_and(|other| std::ptr::eq(other, file))
                        })
                        .flat_map(|font| font.characters.iter().copied())
                        .collect();

                    Self {
                        name: name.clone(),
                        font_size: entry.font_size,
                        padding: entry.character_padding,
                        render_mode: usize::try_from(entry.font_rendering_mode)
                            .ok()
                            .and_then(|mode| Self::RENDER_MODES.get(mode).copied())
                            .unwrap_or(RenderMode::Smooth),
                        characters: characters.into_iter().collect(),
                        line_spacing: entry.line_spacing,
                        ascent: entry.ascent,
                        descent: entry.descent,
                    }
                })
            })
            .collect()
    }
}
