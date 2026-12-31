use greyhack_text_mesh_assets::{TERMINAL_TEXT, TEXT_ASSETS};
use text_mesh_core::{Alignment, Text, TextComponent};
use text_mesh_font::FontSet;
use text_mesh_layout::{
    Layout, LayoutGeometry, Margin, TextLayout, TextSettings, VerticalAlignment,
};
use text_mesh_raster::TextureTable;
use text_mesh_webgl::{Mesh, MeshBuilder, SpriteSheet};

use crate::layout::Rect;
use crate::style::Rgba;
use crate::text::{
    FontAtlasImage, TextAlignment, TextOverflow, TextStyle, TextVerticalAlignment, WindowFontTable,
};

/// The window's texts through text-mesh, the TextMesh Pro port the terminal uses.
#[derive(Debug, Clone)]
pub struct TextEngine {
    sprites: SpriteSheet,
}

#[derive(Debug, Clone)]
pub struct TextPlacement {
    pub layout: Layout,
    pub geometry: LayoutGeometry,
    pub origin: [f32; 2],
    pub color: Rgba,
}

impl TextEngine {
    /// How close the auto-size search gets to the largest size that fits.
    const AUTO_SIZE_STEP: f32 = 0.05;
    /// TextMesh Pro's ellipsis character.
    const ELLIPSIS: char = '\u{2026}';
    /// Wide enough that no text wraps, for preferred widths.
    const NO_WRAP_WIDTH: f32 = 1_000_000.0;

    /// A rich text's characters without its tags, as TextMesh Pro shows them.
    #[must_use]
    pub fn to_plain_text(text: &str) -> String {
        TextComponent::new(Rgba::WHITE.to_color(), 1.0, &TEXT_ASSETS)
            .parse(text)
            .to_plain_text()
    }

    #[must_use]
    pub fn new() -> Self {
        Self {
            sprites: SpriteSheet::from_asset(&TERMINAL_TEXT.font_set.sprites).unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn textures(&self) -> &'static TextureTable<'static> {
        WindowFontTable::get().textures()
    }

    /// The font atlases, for a renderer that draws the meshes on the GPU.
    #[must_use]
    pub fn atlases(&self) -> &'static [FontAtlasImage] {
        WindowFontTable::get().atlases()
    }

    /// The publisher's font file of a TextMesh Pro font, for a page's native editor to show the same face.
    #[must_use]
    pub fn font_file(font: &str) -> Option<&'static [u8]> {
        greyhack_text_mesh_assets::FontFile::find(font).map(|file| file.data)
    }

    #[must_use]
    pub fn font_set(&self, font: &str) -> FontSet {
        WindowFontTable::get().set(font)
    }

    /// `faceInfo.lineHeight / faceInfo.pointSize` of `font`, times `size`.
    #[must_use]
    pub fn line_height(&self, font: &str, size: f32) -> f32 {
        let fonts = self.font_set(font);
        let face = &fonts.font(fonts.primary).face;

        face.line_height / face.point_size * size
    }

    /// TextMesh Pro's `preferredWidth`: the furthest advance without wrapping, plus the margins; an auto-sized text
    /// measures at its largest size.
    #[must_use]
    pub fn preferred_width(&self, text: &str, style: &TextStyle) -> f32 {
        let style = Self::with_size(style, style.auto_size.map_or(style.size, |(_, max)| max));

        self.measure_width(text, &style) + style.margin.left + style.margin.right
    }

    /// TextMesh Pro's `preferredHeight` with the text's rectangle `width` wide.
    #[must_use]
    pub fn preferred_height(&self, text: &str, style: &TextStyle, width: f32) -> f32 {
        let style = Self::with_size(style, style.auto_size.map_or(style.size, |(_, max)| max));
        let rich_text = Self::parse(text, &style);
        let fonts = self.font_set(&style.font);

        TextLayout::new(&fonts, &TEXT_ASSETS, &Self::create_settings(&style))
            .preferred_height(&rich_text, width)
    }

    /// The text laid out in `rect` as TextMesh Pro draws it: auto-sized to fit, and with an ellipsis where it overflows
    /// a line it doesn't wrap.
    #[must_use]
    pub fn place(&self, text: &str, style: &TextStyle, rect: &Rect) -> TextPlacement {
        let style = Self::with_size(style, self.find_size(text, style, rect));
        let available = rect.width - style.margin.left - style.margin.right;
        let text = if style.overflow == TextOverflow::Ellipsis
            && !style.has_word_wrap
            && self.measure_width(text, &style) > available
        {
            self.truncate(text, &style, available)
        } else {
            text.to_owned()
        };
        let rich_text = Self::parse(&text, &style);
        let fonts = self.font_set(&style.font);
        let (layout, geometry) =
            TextLayout::new(&fonts, &TEXT_ASSETS, &Self::create_settings(&style))
                .layout_with_geometry(&rich_text, rect.width, rect.height);

        TextPlacement {
            layout,
            geometry,
            origin: [rect.x, rect.y],
            color: style.color,
        }
    }

    #[must_use]
    pub fn meshes(&self, text: &TextPlacement, offset: [f32; 2]) -> Vec<Mesh> {
        let fonts = WindowFontTable::get().set("");

        MeshBuilder::new(&fonts, &self.sprites, text.color.to_color()).build(
            &text.layout,
            &text.geometry,
            [text.origin[0] + offset[0], text.origin[1] + offset[1]],
        )
    }

    fn measure_width(&self, text: &str, style: &TextStyle) -> f32 {
        let rich_text = Self::parse(text, style);
        let settings = TextSettings {
            word_wrapping: false,
            alignment: Alignment::Left,
            margin: Margin {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            ..Self::create_settings(style)
        };
        let fonts = self.font_set(&style.font);
        let layout = TextLayout::new(&fonts, &TEXT_ASSETS, &settings).layout(
            &rich_text,
            Self::NO_WRAP_WIDTH,
            Self::NO_WRAP_WIDTH,
        );

        layout
            .elements
            .iter()
            .filter(|element| element.visible)
            .map(|element| element.advance)
            .fold(0.0_f32, f32::max)
    }

    /// `enableAutoSizing`: the largest size from `fontSizeMin` to `fontSizeMax` whose text fits the rectangle.
    fn find_size(&self, text: &str, style: &TextStyle, rect: &Rect) -> f32 {
        let Some((min, max)) = style.auto_size else {
            return style.size;
        };
        let available = rect.width - style.margin.left - style.margin.right;
        let does_fit = |size: f32| {
            let style = Self::with_size(style, size);

            (style.has_word_wrap || self.measure_width(text, &style) <= available)
                && self.preferred_height(text, &style, rect.width) <= rect.height
        };

        if does_fit(max) {
            return max;
        }

        let (mut low, mut high) = (min, max);

        while high - low > Self::AUTO_SIZE_STEP {
            let middle = low.midpoint(high);

            if does_fit(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }

        low
    }

    /// The longest start of the text that fits `available` with an ellipsis after it.
    fn truncate(&self, text: &str, style: &TextStyle, available: f32) -> String {
        let characters: Vec<char> = text.chars().collect();
        let with_ellipsis = |count: usize| {
            let mut start: String = characters[..count].iter().collect();

            start.push(Self::ELLIPSIS);

            start
        };
        let (mut low, mut high) = (0, characters.len());

        while low < high {
            let middle = (low + high).div_ceil(2);

            if self.measure_width(&with_ellipsis(middle), style) <= available {
                low = middle;
            } else {
                high = middle - 1;
            }
        }

        with_ellipsis(low)
    }

    fn with_size(style: &TextStyle, size: f32) -> TextStyle {
        TextStyle {
            size,
            ..style.clone()
        }
    }

    fn parse(text: &str, style: &TextStyle) -> Text {
        let component = TextComponent::new(style.color.to_color(), style.size, &TEXT_ASSETS);
        let mut markup = String::new();

        if style.is_bold {
            markup.push_str("<b>");
        }

        if style.is_italic {
            markup.push_str("<i>");
        }

        if style.is_rich_text {
            markup.push_str(text);
        } else {
            markup.push_str("<noparse>");
            markup.push_str(text);
            markup.push_str("</noparse>");
        }

        component.parse(&markup)
    }

    fn create_settings(style: &TextStyle) -> TextSettings {
        TextSettings {
            font_size: style.size,
            alignment: match style.alignment {
                TextAlignment::Left => Alignment::Left,
                TextAlignment::Center => Alignment::Center,
                TextAlignment::Right => Alignment::Right,
                TextAlignment::Justified => Alignment::Justified,
            },
            vertical_alignment: match style.vertical_alignment {
                TextVerticalAlignment::Top => VerticalAlignment::Top,
                TextVerticalAlignment::Middle => VerticalAlignment::Middle,
                TextVerticalAlignment::Bottom => VerticalAlignment::Bottom,
                TextVerticalAlignment::Baseline => VerticalAlignment::Baseline,
                TextVerticalAlignment::Geometry => VerticalAlignment::Geometry,
                TextVerticalAlignment::Capline => VerticalAlignment::Capline,
            },
            character_spacing: style.character_spacing,
            word_spacing: style.word_spacing,
            line_spacing: style.line_spacing,
            line_spacing_max: 0.0,
            paragraph_spacing: style.paragraph_spacing,
            word_wrapping: style.has_word_wrap,
            margin: Margin {
                left: style.margin.left,
                top: style.margin.top,
                right: style.margin.right,
                bottom: style.margin.bottom,
            },
            ..TERMINAL_TEXT.settings
        }
    }
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}
