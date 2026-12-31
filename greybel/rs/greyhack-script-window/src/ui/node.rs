use crate::layout::{Padding, Rect};
use crate::model::HitTarget;
use crate::style::PrefabRect;
use crate::ui::{
    UiCanvasGroup, UiDropdown, UiElement, UiGroup, UiId, UiImage, UiInputField, UiScrollRect,
    UiScrollbar, UiSelectable, UiSlider, UiText, UiToggle,
};

#[derive(Debug, Clone)]
pub(crate) struct UiNode {
    pub(crate) name: String,
    pub(crate) parent: Option<UiId>,
    pub(crate) children: Vec<UiId>,
    pub(crate) is_active: bool,
    pub(crate) transform: PrefabRect,
    /// Where the layout put it, in window units, y down.
    pub(crate) rect: Rect,
    pub(crate) image: Option<UiImage>,
    pub(crate) text: Option<UiText>,
    pub(crate) element: Option<UiElement>,
    pub(crate) group: Option<UiGroup>,
    /// The `ContentSizeFitter` sets the axis to its ideal size.
    pub(crate) fit: [bool; 2],
    pub(crate) canvas_group: Option<UiCanvasGroup>,
    pub(crate) selectable: Option<UiSelectable>,
    pub(crate) toggle: Option<UiToggle>,
    pub(crate) slider: Option<UiSlider>,
    pub(crate) scroll_rect: Option<UiScrollRect>,
    pub(crate) scrollbar: Option<UiScrollbar>,
    pub(crate) input_field: Option<UiInputField>,
    pub(crate) dropdown: Option<UiDropdown>,
    /// A `RectMask2D` with its padding; negative padding widens the mask.
    pub(crate) rect_mask: Option<Padding>,
    /// A stencil `Mask`, clipping to the rectangle.
    pub(crate) has_mask: bool,
    /// What a pointer over a graphic at or below this node hits.
    pub(crate) target: Option<HitTarget>,
    /// The content's scroll from the top, for a `ScrollRect`'s content and a text field's text.
    pub(crate) scroll: f32,
}
