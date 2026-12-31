use serde::Serialize;

use crate::layout::Rect;
use crate::style::Rgba;
use crate::text::TextStyle;

/// What a renderer draws for a window, in order, with the regions a pointer can hit (the last region containing a
/// point is on top), the focus chain, the selection and the text field being edited. Coordinates are window units
/// from the dialog's top left corner; `bounds` contains everything drawn, the glow around the dialog too.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayList {
    pub width: f32,
    pub height: f32,
    pub bounds: Rect,
    pub items: Vec<DisplayItem>,
    pub regions: Vec<HitRegion>,
    pub focus: Vec<String>,
    pub selection: Option<HitPart>,
    pub editor: Option<EditorOverlay>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum DisplayItem {
    /// An image without a sprite, or a caret or selection.
    Fill {
        rect: Rect,
        color: Rgba,
        clip: Option<Rect>,
    },
    /// An image of a sprite of `script-window.json`, tinted by `color`. The sprite's trimmed margins, `padding`, stay
    /// empty; a sliced sprite retains its `border` (both left, bottom, right, top, in window units, the border including
    /// the padding) and stretches its middle.
    Sprite {
        rect: Rect,
        sprite: String,
        #[serde(rename = "is_sliced")]
        is_slice: bool,
        padding: [f32; 4],
        border: [f32; 4],
        has_fill_center: bool,
        color: Rgba,
        clip: Option<Rect>,
    },
    /// A TextMesh Pro text laid out in `rect`.
    Text {
        rect: Rect,
        text: String,
        style: TextStyle,
        clip: Option<Rect>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HitRegion {
    pub rect: Rect,
    pub part: HitPart,
}

/// A [`HitTarget`] by widget id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum HitPart {
    Close,
    Minimize,
    Maximize,
    Title,
    Body,
    Widget { id: String },
    ListItem { id: String, index: usize },
    PopupItem { id: String, index: usize },
    Blocker,
}

/// The text field being edited, for a page that edits it in a native field over the window.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorOverlay {
    pub id: String,
    /// The text's rectangle, scrolled.
    pub rect: Rect,
    /// The text viewport's mask.
    pub clip: Rect,
    pub text: String,
    /// The caret and the selection's other end, in characters.
    pub caret: usize,
    pub anchor: usize,
    pub is_password: bool,
    pub is_multiline: bool,
    pub character_limit: usize,
    pub style: TextStyle,
    pub caret_color: Rgba,
    pub caret_width: f32,
    pub selection_color: Rgba,
}
