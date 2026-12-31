use crate::layout::Padding;
use crate::style::Rgba;
use crate::text::TextStyle;
use crate::ui::{ColorBlock, UiId};

#[derive(Debug, Clone)]
pub(crate) struct UiImage {
    pub(crate) is_enabled: bool,
    pub(crate) color: Rgba,
    pub(crate) sprite: Option<String>,
    pub(crate) kind: ImageKind,
    pub(crate) has_fill_center: bool,
    pub(crate) pixels_per_unit_multiplier: f32,
    pub(crate) is_raycast_target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageKind {
    Simple,
    Slice,
    Tile,
    Fill,
}

/// A `TextMeshProUGUI`, or a legacy `Text` drawn with the TextMesh Pro asset of its font.
#[derive(Debug, Clone)]
pub(crate) struct UiText {
    pub(crate) is_enabled: bool,
    pub(crate) content: String,
    pub(crate) style: TextStyle,
    pub(crate) is_raycast_target: bool,
}

/// A `LayoutElement`; negative values are unset.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UiElement {
    pub(crate) min: [f32; 2],
    pub(crate) ideal: [f32; 2],
    pub(crate) flexible: [f32; 2],
    pub(crate) ignores_layout: bool,
}

/// A `HorizontalLayoutGroup` or `VerticalLayoutGroup`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UiGroup {
    pub(crate) is_vertical: bool,
    pub(crate) padding: Padding,
    pub(crate) spacing: f32,
    /// The `TextAnchor` as shares along each axis from the top left.
    pub(crate) alignment: [f32; 2],
    pub(crate) controls_size: [bool; 2],
    pub(crate) expands_children: [bool; 2],
    pub(crate) reverses_order: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiCanvasGroup {
    pub(crate) alpha: f32,
    pub(crate) is_interactable: bool,
    pub(crate) blocks_raycasts: bool,
    pub(crate) ignores_parent_groups: bool,
}

/// A `Selectable`: `Button`, `Toggle`, `TMP_InputField`, `TMP_Dropdown`, `Scrollbar` or `Slider`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UiSelectable {
    pub(crate) uses_color_tint: bool,
    pub(crate) colors: ColorBlock,
    pub(crate) is_interactable: bool,
    pub(crate) target: Option<UiId>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiToggle {
    pub(crate) graphic: Option<UiId>,
    pub(crate) is_on: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiSlider {
    pub(crate) fill: Option<UiId>,
    pub(crate) value: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiScrollRect {
    pub(crate) content: Option<UiId>,
    pub(crate) viewport: Option<UiId>,
    pub(crate) scrollbar: Option<UiId>,
    pub(crate) visibility: ScrollbarVisibility,
    pub(crate) spacing: f32,
    pub(crate) sensitivity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollbarVisibility {
    Permanent,
    AutoHide,
    AutoHideAndExpandViewport,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiScrollbar {
    pub(crate) handle: Option<UiId>,
    pub(crate) is_top_to_bottom: bool,
    pub(crate) value: f32,
    pub(crate) size: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiInputField {
    pub(crate) viewport: Option<UiId>,
    pub(crate) text: Option<UiId>,
    pub(crate) placeholder: Option<UiId>,
    pub(crate) scrollbar: Option<UiId>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UiDropdown {
    pub(crate) template: Option<UiId>,
    pub(crate) caption: Option<UiId>,
    pub(crate) item_text: Option<UiId>,
}
