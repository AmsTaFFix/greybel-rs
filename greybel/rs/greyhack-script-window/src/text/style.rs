use serde::Serialize;

use crate::layout::Padding;
use crate::style::Rgba;

/// A `TextMeshProUGUI`'s settings, or a legacy `Text`'s with the TextMesh Pro asset of its font.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub font: String,
    pub size: f32,
    pub color: Rgba,
    pub is_bold: bool,
    pub is_italic: bool,
    pub alignment: TextAlignment,
    pub vertical_alignment: TextVerticalAlignment,
    #[serde(rename = "isWrapping")]
    pub has_word_wrap: bool,
    pub overflow: TextOverflow,
    pub is_rich_text: bool,
    pub margin: Padding,
    /// `enableAutoSizing` between `fontSizeMin` and `fontSizeMax`.
    pub auto_size: Option<(f32, f32)>,
    pub character_spacing: f32,
    pub word_spacing: f32,
    pub line_spacing: f32,
    pub paragraph_spacing: f32,
    /// A legacy `Text`'s dynamic font: the software raster draws the text with the font's glyph bitmaps when they are
    /// baked at the text's pixel size, and with the TextMesh Pro asset of `font` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitmap_font: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
    Justified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextVerticalAlignment {
    Top,
    Middle,
    Bottom,
    Baseline,
    Geometry,
    Capline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TextOverflow {
    Overflow,
    Ellipsis,
    Truncate,
}
