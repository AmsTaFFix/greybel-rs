use text_mesh_layout::{Element, ElementKind, Layout, LineCause};

use super::diagnostic::DiagnosticKind;

pub(crate) struct LayoutCheck<'a> {
    layout: &'a Layout,
    padding: f32,
    overlap_glyphs: &'a [char],
}

impl<'a> LayoutCheck<'a> {
    const EDGE_TOLERANCE: f32 = 0.5;
    const OVERLAP_SHARE: f32 = 0.25;
    /// Block glyphs drawn over each other by less than this share of the narrower one close the seams between them,
    /// as negative `<cspace>` does for pictures made of blocks, and each still shows most of its cell.
    const SEAM_SHARE: f32 = 0.5;

    pub(crate) const fn new(layout: &'a Layout, padding: f32, overlap_glyphs: &'a [char]) -> Self {
        Self {
            layout,
            padding,
            overlap_glyphs,
        }
    }

    pub(crate) fn diagnostics(&self, has_overlap_diagnostics: bool) -> Vec<DiagnosticKind> {
        let mut diagnostics = Vec::new();
        let rows = self.layout.lines.len();
        let explicit_breaks = self.row_count(LineCause::Explicit);
        let wraps = self.row_count(LineCause::Wrap);

        if wraps > 0 {
            diagnostics.push(DiagnosticKind::RowCount {
                rows,
                explicit_breaks,
                wraps,
            });
        }

        let visible_elements: Vec<&Element> = self
            .layout
            .elements
            .iter()
            .filter(|element| element.visible)
            .collect();
        let right = visible_elements
            .iter()
            .map(|element| element.right)
            .fold(f32::MIN, f32::max);
        let left = visible_elements
            .iter()
            .map(|element| element.left)
            .fold(f32::MAX, f32::min);

        let right_edge = self.layout.width + self.padding;

        if right > right_edge + Self::EDGE_TOLERANCE {
            diagnostics.push(DiagnosticKind::RightEdge {
                distance: right - right_edge,
            });
        }

        if left < -self.padding - Self::EDGE_TOLERANCE {
            diagnostics.push(DiagnosticKind::LeftEdge {
                distance: -self.padding - left,
            });
        }

        if has_overlap_diagnostics {
            diagnostics.extend(self.find_overlap_diagnostic(&visible_elements));
        }

        diagnostics
    }

    fn row_count(&self, cause: LineCause) -> usize {
        self.layout
            .lines
            .iter()
            .filter(|line| line.cause == cause)
            .count()
    }

    fn find_overlap_diagnostic(&self, visible_elements: &[&Element]) -> Option<DiagnosticKind> {
        let mut pairs = 0;
        let mut first = None;

        for row in 0..self.layout.lines.len() {
            let mut boxes: Vec<(usize, &Element)> = visible_elements
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, element)| {
                    element.line == row && element.right > element.left && !element.is_transparent()
                })
                .collect();

            boxes.sort_by(|(_, a), (_, b)| a.left.total_cmp(&b.left));

            for (index, &(order, element)) in boxes.iter().enumerate() {
                for &(other_order, other) in &boxes[..index] {
                    let overlap_width = other.right.min(element.right) - element.left;
                    let narrower_width =
                        (other.right - other.left).min(element.right - element.left);

                    if overlap_width > narrower_width * Self::OVERLAP_SHARE
                        && Self::has_vertical_overlap(element, other)
                        && !Self::is_seam(element, other, overlap_width / narrower_width)
                        && !self.is_overlap_glyph(element)
                        && !self.is_overlap_glyph(other)
                    {
                        pairs += 1;
                        first.get_or_insert(if order > other_order {
                            (other, element)
                        } else {
                            (element, other)
                        });
                    }
                }
            }
        }

        let (underlay, overlay) = first?;

        Some(DiagnosticKind::Overlap {
            underlay: Self::format_element(underlay),
            overlay: Self::format_element(overlay),
            pairs,
        })
    }

    fn is_overlap_glyph(&self, element: &Element) -> bool {
        matches!(element.kind, ElementKind::Glyph { character, .. } if self.overlap_glyphs.contains(&character))
    }

    fn has_vertical_overlap(element: &Element, other: &Element) -> bool {
        element.bottom.min(other.bottom) > element.top.max(other.top)
    }

    fn is_seam(element: &Element, other: &Element, overlap_share: f32) -> bool {
        overlap_share < Self::SEAM_SHARE && Self::is_block(element) && Self::is_block(other)
    }

    fn is_block(element: &Element) -> bool {
        matches!(element.kind, ElementKind::Glyph { character, .. } if ('\u{2580}'..='\u{259f}').contains(&character))
    }

    fn format_element(element: &Element) -> String {
        match element.kind {
            ElementKind::Glyph { character, .. } => format!("{character:?}"),
            ElementKind::Sprite { index, .. } => format!("sprite {index}"),
        }
    }
}
