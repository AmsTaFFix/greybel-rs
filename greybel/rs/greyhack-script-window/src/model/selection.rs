use crate::model::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Selection {
    Widget(NodeId),
    ListItem(NodeId, usize),
    PopupItem(NodeId, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitTarget {
    Close,
    Minimize,
    Maximize,
    Title,
    Body,
    Widget(NodeId),
    ListItem(NodeId, usize),
    PopupItem(NodeId, usize),
    /// The full-screen blocker behind an open dropdown list.
    Blocker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub(crate) node: NodeId,
    /// The caret, in characters.
    pub(crate) caret: usize,
    /// The selection's other end; the caret's position when nothing is selected.
    pub(crate) anchor: usize,
    /// The text when edit began, for Escape.
    pub(crate) original: String,
}
