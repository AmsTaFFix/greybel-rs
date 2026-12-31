use text_mesh_core::{Alignment, Color, Style};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementKind {
    Glyph { character: char, font: usize },
    Sprite { index: u32, color: Color },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Element {
    pub kind: ElementKind,
    pub style: Style,
    pub line: usize,
    pub visible: bool,
    pub origin: f32,
    pub advance: f32,
    pub baseline: f32,
    pub ascender: f32,
    pub descender: f32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub point_size: f32,
    pub scale: f32,
}

impl Element {
    #[must_use]
    pub fn is_transparent(&self) -> bool {
        let color = match self.kind {
            ElementKind::Glyph { .. } => self.style.color,
            ElementKind::Sprite { color, .. } => color,
        };

        color.a == 0
            && self
                .style
                .highlight
                .is_none_or(|highlight| highlight.a == 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCause {
    #[default]
    Start,
    Explicit,
    Wrap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub first: usize,
    pub last: usize,
    pub cause: LineCause,
    pub ascender: f32,
    pub descender: f32,
    pub baseline: f32,
    pub line_height: f32,
    pub width: f32,
    pub length: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub alignment: Alignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Quad {
    pub bottom_left: Position,
    pub top_left: Position,
    pub top_right: Position,
    pub bottom_right: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ElementGeometry {
    pub quad: Quad,
    pub font: usize,
    pub base_font: Option<usize>,
    pub padding: f32,
    pub style_padding: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LineGeometry {
    pub first_visible: usize,
    pub last_visible: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutGeometry {
    pub elements: Vec<ElementGeometry>,
    pub lines: Vec<LineGeometry>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub preferred_height: f32,
    pub elements: Vec<Element>,
    pub lines: Vec<Line>,
}
