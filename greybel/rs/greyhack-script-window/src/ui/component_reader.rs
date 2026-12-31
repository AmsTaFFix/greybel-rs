use serde_json::{Map, Value};

use crate::layout::Padding;
use crate::style::Rgba;
use crate::text::{TextAlignment, TextOverflow, TextStyle, TextVerticalAlignment};
use crate::ui::{
    ColorBlock, ImageKind, UiCanvasGroup, UiElement, UiGroup, UiImage, UiText, UiTree,
};

impl UiTree {
    pub(crate) fn component<'a>(
        components: &'a Map<String, Value>,
        name: &str,
    ) -> Option<&'a Map<String, Value>> {
        components
            .get(name)
            .and_then(Value::as_object)
            .filter(|component| component.get("enabled").and_then(Value::as_bool) != Some(false))
    }

    pub(crate) fn read_image(components: &Map<String, Value>) -> Option<UiImage> {
        let image = components.get("Image").and_then(Value::as_object)?;

        Some(UiImage {
            is_enabled: image.get("enabled").and_then(Value::as_bool) != Some(false),
            color: Self::read_color(image, "color"),
            sprite: image
                .get("sprite")
                .and_then(Value::as_str)
                .map(str::to_owned),
            kind: match image.get("type").and_then(Value::as_str) {
                Some("Sliced") => ImageKind::Slice,
                Some("Tiled") => ImageKind::Tile,
                Some("Filled") => ImageKind::Fill,
                _ => ImageKind::Simple,
            },
            has_fill_center: image.get("fillCenter").and_then(Value::as_bool) != Some(false),
            pixels_per_unit_multiplier: image
                .get("pixelsPerUnitMultiplier")
                .map_or(1.0, |_| Self::read(image, "pixelsPerUnitMultiplier")),
            is_raycast_target: Self::read_flag(image, "raycastTarget"),
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "A TextMesh Pro text and a legacy text"
    )]
    pub(crate) fn read_text(components: &Map<String, Value>) -> Option<UiText> {
        if let Some(text) = components.get("TextMeshProUGUI").and_then(Value::as_object) {
            let style = text
                .get("fontStyle")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let read_margin = |name: &str| Self::read_inner(text, "margin", name);

            return Some(UiText {
                is_enabled: text.get("enabled").and_then(Value::as_bool) != Some(false),
                content: text
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                style: TextStyle {
                    font: text
                        .get("fontAsset")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    size: Self::read(text, "fontSize"),
                    color: Self::read_color(text, "fontColor"),
                    is_bold: style.contains("Bold"),
                    is_italic: style.contains("Italic"),
                    alignment: Self::read_alignment(
                        text.get("horizontalAlignment").and_then(Value::as_str),
                    ),
                    vertical_alignment: Self::read_vertical_alignment(
                        text.get("verticalAlignment").and_then(Value::as_str),
                    ),
                    has_word_wrap: Self::read_flag(text, "enableWordWrapping"),
                    overflow: match text.get("overflowMode").and_then(Value::as_str) {
                        Some("Ellipsis") => TextOverflow::Ellipsis,
                        Some("Truncate") => TextOverflow::Truncate,
                        _ => TextOverflow::Overflow,
                    },
                    is_rich_text: Self::read_flag(text, "isRichText"),
                    margin: Padding::new(
                        read_margin("x"),
                        read_margin("z"),
                        read_margin("y"),
                        read_margin("w"),
                    ),
                    auto_size: Self::read_flag(text, "enableAutoSizing").then(|| {
                        (
                            Self::read(text, "fontSizeMin"),
                            Self::read(text, "fontSizeMax"),
                        )
                    }),
                    character_spacing: Self::read(text, "characterSpacing"),
                    word_spacing: Self::read(text, "wordSpacing"),
                    line_spacing: Self::read(text, "lineSpacing"),
                    paragraph_spacing: Self::read(text, "paragraphSpacing"),
                    bitmap_font: None,
                },
                is_raycast_target: Self::read_flag(text, "raycastTarget"),
            });
        }

        let text = components.get("Text").and_then(Value::as_object)?;
        let font = text.get("fontData").and_then(Value::as_object)?;
        let anchor = font
            .get("alignment")
            .and_then(Value::as_str)
            .unwrap_or("UpperLeft");
        let style = font
            .get("fontStyle")
            .and_then(Value::as_str)
            .unwrap_or_default();

        Some(UiText {
            is_enabled: text.get("enabled").and_then(Value::as_bool) != Some(false),
            content: text
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            style: TextStyle {
                font: format!(
                    "{} SDF",
                    font.get("font")
                        .and_then(Value::as_str)
                        .unwrap_or("Rubik-Regular")
                ),
                size: Self::read(font, "fontSize"),
                color: Self::read_color(text, "color"),
                is_bold: style.contains("Bold"),
                is_italic: style.contains("Italic"),
                alignment: if anchor.ends_with("Center") {
                    TextAlignment::Center
                } else if anchor.ends_with("Right") {
                    TextAlignment::Right
                } else {
                    TextAlignment::Left
                },
                vertical_alignment: if anchor.starts_with("Middle") {
                    TextVerticalAlignment::Middle
                } else if anchor.starts_with("Lower") {
                    TextVerticalAlignment::Bottom
                } else {
                    TextVerticalAlignment::Top
                },
                has_word_wrap: font.get("horizontalOverflow").and_then(Value::as_str)
                    == Some("Wrap"),
                overflow: TextOverflow::Overflow,
                is_rich_text: Self::read_flag(font, "richText"),
                margin: Padding::default(),
                auto_size: None,
                character_spacing: 0.0,
                word_spacing: 0.0,
                line_spacing: 0.0,
                paragraph_spacing: 0.0,
                bitmap_font: Some(
                    font.get("font")
                        .and_then(Value::as_str)
                        .unwrap_or("Rubik-Regular")
                        .to_owned(),
                ),
            },
            is_raycast_target: Self::read_flag(text, "raycastTarget"),
        })
    }

    pub(crate) fn read_element(components: &Map<String, Value>) -> Option<UiElement> {
        let element = Self::component(components, "LayoutElement")?;
        let read = |name: &str| Self::read(element, name);

        Some(UiElement {
            min: [read("minWidth"), read("minHeight")],
            ideal: [read("preferredWidth"), read("preferredHeight")],
            flexible: [read("flexibleWidth"), read("flexibleHeight")],
            ignores_layout: Self::read_flag(element, "ignoreLayout"),
        })
    }

    pub(crate) fn read_group(components: &Map<String, Value>) -> Option<UiGroup> {
        let (group, is_vertical) = Self::component(components, "VerticalLayoutGroup")
            .map(|group| (group, true))
            .or_else(|| {
                Self::component(components, "HorizontalLayoutGroup").map(|group| (group, false))
            })?;
        let read_padding = |name: &str| Self::read_inner(group, "padding", name);
        let anchor = group
            .get("childAlignment")
            .and_then(Value::as_str)
            .unwrap_or("UpperLeft");
        let horizontal = if anchor.ends_with("Center") {
            0.5
        } else if anchor.ends_with("Right") {
            1.0
        } else {
            0.0
        };
        let vertical = if anchor.starts_with("Middle") {
            0.5
        } else if anchor.starts_with("Lower") {
            1.0
        } else {
            0.0
        };

        Some(UiGroup {
            is_vertical,
            padding: Padding::new(
                read_padding("left"),
                read_padding("right"),
                read_padding("top"),
                read_padding("bottom"),
            ),
            spacing: Self::read(group, "spacing"),
            alignment: [horizontal, vertical],
            controls_size: [
                Self::read_flag(group, "childControlWidth"),
                Self::read_flag(group, "childControlHeight"),
            ],
            expands_children: [
                Self::read_flag(group, "childForceExpandWidth"),
                Self::read_flag(group, "childForceExpandHeight"),
            ],
            reverses_order: Self::read_flag(group, "reverseArrangement"),
        })
    }

    pub(crate) fn read_fit(components: &Map<String, Value>) -> [bool; 2] {
        let Some(fitter) = Self::component(components, "ContentSizeFitter") else {
            return [false, false];
        };
        let has_preferred_size =
            |name: &str| fitter.get(name).and_then(Value::as_str) == Some("PreferredSize");

        [
            has_preferred_size("horizontalFit"),
            has_preferred_size("verticalFit"),
        ]
    }

    pub(crate) fn read_canvas_group(components: &Map<String, Value>) -> Option<UiCanvasGroup> {
        let group = Self::component(components, "CanvasGroup")?;

        Some(UiCanvasGroup {
            alpha: Self::read(group, "alpha"),
            is_interactable: Self::read_flag(group, "interactable"),
            blocks_raycasts: Self::read_flag(group, "blocksRaycasts"),
            ignores_parent_groups: Self::read_flag(group, "ignoreParentGroups"),
        })
    }

    pub(crate) fn read_colors(selectable: &Map<String, Value>) -> ColorBlock {
        let Some(colors) = selectable.get("colors").and_then(Value::as_object) else {
            return ColorBlock::UNITY_DEFAULT;
        };

        ColorBlock {
            normal: Self::read_color(colors, "normalColor"),
            highlight: Self::read_color(colors, "highlightedColor"),
            press: Self::read_color(colors, "pressedColor"),
            selection: Self::read_color(colors, "selectedColor"),
            inactive: Self::read_color(colors, "disabledColor"),
            multiplier: Self::read(colors, "colorMultiplier"),
        }
    }

    fn read_alignment(value: Option<&str>) -> TextAlignment {
        match value {
            Some("Center") => TextAlignment::Center,
            Some("Right") => TextAlignment::Right,
            Some("Justified" | "Flush") => TextAlignment::Justified,
            _ => TextAlignment::Left,
        }
    }

    fn read_vertical_alignment(value: Option<&str>) -> TextVerticalAlignment {
        match value {
            Some("Middle") => TextVerticalAlignment::Middle,
            Some("Bottom") => TextVerticalAlignment::Bottom,
            Some("Baseline") => TextVerticalAlignment::Baseline,
            Some("Geometry") => TextVerticalAlignment::Geometry,
            Some("Capline") => TextVerticalAlignment::Capline,
            _ => TextVerticalAlignment::Top,
        }
    }

    fn read_color(component: &Map<String, Value>, name: &str) -> Rgba {
        component
            .get(name)
            .and_then(Rgba::from_unity)
            .unwrap_or(Rgba::WHITE)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Unity's serialized numbers are single-precision"
    )]
    pub(crate) fn read(component: &Map<String, Value>, name: &str) -> f32 {
        component
            .get(name)
            .and_then(Value::as_f64)
            .unwrap_or_default() as f32
    }

    /// A number of an object field, such as `padding.left`.
    pub(crate) fn read_inner(component: &Map<String, Value>, field: &str, name: &str) -> f32 {
        component
            .get(field)
            .and_then(Value::as_object)
            .map_or(0.0, |inner| Self::read(inner, name))
    }

    pub(crate) fn read_flag(component: &Map<String, Value>, name: &str) -> bool {
        component
            .get(name)
            .and_then(Value::as_bool)
            .unwrap_or_default()
    }
}
