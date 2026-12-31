use text_mesh_core::Alignment;
use text_mesh_layout::{Element, Layout, Line};

#[derive(Clone, Copy)]
pub struct LineMetrics {
    pub ascender: f32,
    pub descender: f32,
    pub baseline: f32,
}

#[must_use]
pub fn create_single_line(elements: Vec<Element>, height: f32, metrics: LineMetrics) -> Layout {
    let LineMetrics {
        ascender,
        descender,
        baseline,
    } = metrics;

    Layout {
        width: 200.0,
        height,
        preferred_height: height,
        lines: vec![Line {
            first: 0,
            last: elements.len().saturating_sub(1),
            cause: text_mesh_layout::LineCause::Start,
            ascender,
            descender,
            baseline,
            line_height: 20.0,
            width: 200.0,
            length: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
            alignment: Alignment::Left,
        }],
        elements,
    }
}
