use std::borrow::Cow;

use greyhack_text_mesh_assets::TERMINAL_TEXT;
use serde::Deserialize;
use text_mesh_font::{
    FaceInfo, FontAsset, FontAtlas, FontStyleSettings, Glyph, GlyphMetrics, GlyphRect, RenderMode,
    SdfMaterial,
};

use crate::style::WindowSetup;
use crate::text::FontBake;

/// A font of the window that the terminal's assets lack, as text-mesh-font-builder bakes its atlases: the game's asset
/// creation settings (sampling point size, padding, render mode and atlas size), so its distance field is the game's.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowFontSpec {
    pub name: String,
    pub point_size: u16,
    pub padding: u16,
    pub atlas_width: u16,
    pub atlas_height: u16,
    pub render_mode: RenderMode,
    pub style: FontStyleSettings,
    pub material: Option<SdfMaterial>,
    pub characters: Vec<char>,
    /// The game's atlas rectangle of each character: x, y, width, height and atlas.
    pub rects: Vec<(char, [i32; 5])>,
}

impl WindowFontSpec {
    /// The window's fonts that aren't among the terminal's, in `script-window.json`'s order.
    #[must_use]
    pub fn all() -> Vec<Self> {
        FontSpec::read_all()
            .iter()
            .map(|spec| Self {
                name: spec.name.clone(),
                point_size: spec.point_size,
                padding: spec.padding,
                atlas_width: spec.atlas_width,
                atlas_height: spec.atlas_height,
                render_mode: RenderMode::from_unity(spec.render_mode).unwrap_or(RenderMode::Sdfaa),
                style: spec.style(),
                material: spec.material(),
                characters: spec
                    .characters
                    .iter()
                    .filter_map(|character| char::from_u32(character.unicode))
                    .collect(),
                rects: spec
                    .characters
                    .iter()
                    .filter_map(|character| {
                        Some((
                            char::from_u32(character.unicode)?,
                            [
                                character.x,
                                character.y,
                                character.rect_width,
                                character.rect_height,
                                character.atlas,
                            ],
                        ))
                    })
                    .collect(),
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FontSpec {
    #[serde(default)]
    kind: String,
    pub(crate) name: String,
    point_size: u16,
    padding: u16,
    atlas_width: u16,
    atlas_height: u16,
    render_mode: u32,
    face: FaceSpec,
    properties: PropertiesSpec,
    #[serde(default)]
    floats: Vec<FloatSpec>,
    #[serde(default)]
    fallbacks: Vec<String>,
    characters: Vec<CharacterSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FaceSpec {
    point_size: f32,
    scale: f32,
    line_height: f32,
    ascent_line: f32,
    cap_line: f32,
    mean_line: f32,
    baseline: f32,
    descent_line: f32,
    superscript_offset: f32,
    superscript_size: f32,
    subscript_offset: f32,
    subscript_size: f32,
    underline_offset: f32,
    underline_thickness: f32,
    strikethrough_offset: f32,
    strikethrough_thickness: f32,
    tab_width: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropertiesSpec {
    normal_style: f32,
    normal_spacing_offset: f32,
    bold_style: f32,
    bold_spacing: f32,
    italic_style: u8,
    tab_size: u8,
}

#[derive(Deserialize)]
struct FloatSpec {
    name: String,
    value: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CharacterSpec {
    unicode: u32,
    advance: f32,
    bearing_x: f32,
    bearing_y: f32,
    width: f32,
    height: f32,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    rect_width: i32,
    #[serde(default)]
    rect_height: i32,
    #[serde(default)]
    atlas: i32,
}

impl FontSpec {
    pub(crate) fn read_all() -> Vec<Self> {
        let terminal = &TERMINAL_TEXT.font_set;

        WindowSetup::game()
            .fonts
            .values()
            .filter_map(|value| serde_json::from_value::<Self>(value.clone()).ok())
            .filter(|spec| spec.kind == "TMP_FontAsset" && terminal.find(&spec.name).is_none())
            .collect()
    }

    fn style(&self) -> FontStyleSettings {
        FontStyleSettings {
            normal_style: self.properties.normal_style,
            normal_spacing_offset: self.properties.normal_spacing_offset,
            bold_style: self.properties.bold_style,
            bold_spacing: self.properties.bold_spacing,
            italic_style: self.properties.italic_style,
            tab_size: self.properties.tab_size,
        }
    }

    /// The game's asset with the glyph rectangles of the bake atlas; without one, glyphs retain their metrics and draw
    /// nothing.
    pub(crate) fn asset(&self, names: &[String], bake: Option<&FontBake>) -> FontAsset {
        let render_mode = RenderMode::from_unity(self.render_mode).unwrap_or(RenderMode::Sdfaa);
        let find_rect = |character: char| {
            bake.and_then(|bake| {
                bake.glyphs
                    .iter()
                    .find(|glyph| glyph[0] == u32::from(character))
            })
            .map_or_else(GlyphRect::default, |glyph| GlyphRect {
                x: u16::try_from(glyph[1]).unwrap_or_default(),
                y: u16::try_from(glyph[2]).unwrap_or_default(),
                width: u16::try_from(glyph[3]).unwrap_or_default(),
                height: u16::try_from(glyph[4]).unwrap_or_default(),
                atlas: u8::try_from(glyph[5]).unwrap_or_default(),
            })
        };
        let glyphs: Vec<Glyph> = self
            .characters
            .iter()
            .filter_map(|character| {
                let unicode = char::from_u32(character.unicode)?;

                Some(Glyph {
                    character: unicode,
                    metrics: GlyphMetrics {
                        width: character.width,
                        height: character.height,
                        bearing_x: character.bearing_x,
                        bearing_y: character.bearing_y,
                        advance: character.advance,
                    },
                    rect: find_rect(unicode),
                })
            })
            .collect();
        let face = &self.face;

        FontAsset {
            name: Cow::Owned(self.name.clone()),
            face: FaceInfo {
                point_size: face.point_size,
                scale: face.scale,
                line_height: face.line_height,
                ascent_line: face.ascent_line,
                cap_line: face.cap_line,
                mean_line: face.mean_line,
                baseline: face.baseline,
                descent_line: face.descent_line,
                superscript_offset: face.superscript_offset,
                superscript_size: face.superscript_size,
                subscript_offset: face.subscript_offset,
                subscript_size: face.subscript_size,
                underline_offset: face.underline_offset,
                underline_thickness: face.underline_thickness,
                strikethrough_offset: face.strikethrough_offset,
                strikethrough_thickness: face.strikethrough_thickness,
                tab_width: face.tab_width,
            },
            style: self.style(),
            fallbacks: Cow::Owned(
                self.fallbacks
                    .iter()
                    .filter_map(|name| names.iter().position(|font| font == name))
                    .collect(),
            ),
            material: self.material(),
            atlas: Some(FontAtlas {
                width: self.atlas_width,
                height: self.atlas_height,
                padding: self.padding,
                render_mode,
                count: bake.map_or(0, |bake| {
                    u8::try_from(bake.atlases.len()).unwrap_or(u8::MAX)
                }),
            }),
            ..FontAsset::default()
        }
        .with_glyphs(glyphs)
    }

    fn material(&self) -> Option<SdfMaterial> {
        let find = |name: &str| {
            self.floats
                .iter()
                .find(|float| float.name == name)
                .map(|float| float.value)
        };

        Some(SdfMaterial {
            gradient_scale: find("_GradientScale")?,
            face_dilate: find("_FaceDilate").unwrap_or_default(),
            outline_width: find("_OutlineWidth").unwrap_or_default(),
            outline_softness: find("_OutlineSoftness").unwrap_or_default(),
            weight_normal: find("_WeightNormal").unwrap_or_default(),
            weight_bold: find("_WeightBold").unwrap_or_default(),
            sharpness: find("_Sharpness").unwrap_or(SdfMaterial::LEGACY_SHARPNESS),
        })
    }
}
