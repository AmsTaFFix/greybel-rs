use text_mesh_layout::{Element, ElementKind};

use super::diagnostic::{DiagnosticKind, LineDiagnostic};
use super::overlap_exemption::OverlapExemption;
use crate::view::ViewLine;

/// Glyphs of one terminal line drawn over glyphs of another. Grey Hack's terminal list stacks its lines by the order
/// it created or recycled their views, so which line is on top changes with how the lines were printed.
pub(crate) struct LineOverlapCheck<'a> {
    lines: &'a [ViewLine],
    overlap_glyphs: &'a [char],
}

struct OffsetElement<'a> {
    element: &'a Element,
    offset: f32,
}

impl<'a> LineOverlapCheck<'a> {
    const BLOCK_SEAM_SHARE: f32 = 0.5;
    const OVERLAP_SHARE: f32 = 0.25;

    pub(crate) const fn new(lines: &'a [ViewLine], overlap_glyphs: &'a [char]) -> Self {
        Self {
            lines,
            overlap_glyphs,
        }
    }

    pub(crate) fn diagnostics(&self, exemption: &OverlapExemption) -> Vec<LineDiagnostic> {
        let offset_elements: Vec<Vec<OffsetElement<'_>>> = self
            .lines
            .iter()
            .map(|line| {
                line.layout()
                    .elements
                    .iter()
                    .filter(|element| {
                        element.visible && !element.is_transparent() && element.right > element.left
                    })
                    .map(|element| OffsetElement {
                        element,
                        offset: line.top(),
                    })
                    .collect()
            })
            .collect();
        let extents: Vec<Option<(f32, f32)>> = offset_elements
            .iter()
            .map(|line| Self::extent(line))
            .collect();
        let mut diagnostics = Vec::new();

        for later in 0..offset_elements.len() {
            if exemption.contains(later + 1) {
                continue;
            }

            let Some(later_extent) = extents[later] else {
                continue;
            };

            for earlier in 0..later {
                if exemption.contains(earlier + 1) {
                    continue;
                }

                let Some(earlier_extent) = extents[earlier] else {
                    continue;
                };

                if later_extent.0 >= earlier_extent.1 || earlier_extent.0 >= later_extent.1 {
                    continue;
                }

                let pairs = self.count_overlaps(&offset_elements[earlier], &offset_elements[later]);

                if pairs > 0 {
                    diagnostics.push(LineDiagnostic::new(
                        later + 1,
                        DiagnosticKind::LineOverlap {
                            earlier_line: earlier + 1,
                            pairs,
                        },
                    ));
                }
            }
        }

        diagnostics
    }

    fn extent(elements: &[OffsetElement<'_>]) -> Option<(f32, f32)> {
        elements.iter().fold(None, |extent, entry| {
            let top = entry.element.top + entry.offset;
            let bottom = entry.element.bottom + entry.offset;

            Some(extent.map_or((top, bottom), |(start, end): (f32, f32)| {
                (start.min(top), end.max(bottom))
            }))
        })
    }

    fn count_overlaps(&self, earlier: &[OffsetElement<'_>], later: &[OffsetElement<'_>]) -> usize {
        later
            .iter()
            .filter(|entry| !self.is_overlap_glyph(entry.element))
            .map(|entry| {
                earlier
                    .iter()
                    .filter(|other| {
                        !self.is_overlap_glyph(other.element) && Self::is_overlap(other, entry)
                    })
                    .count()
            })
            .sum()
    }

    fn is_overlap_glyph(&self, element: &Element) -> bool {
        matches!(element.kind, ElementKind::Glyph { character, .. } if self.overlap_glyphs.contains(&character))
    }

    fn is_overlap(first: &OffsetElement<'_>, second: &OffsetElement<'_>) -> bool {
        let (a, b) = (first.element, second.element);
        let width = a.right.min(b.right) - a.left.max(b.left);
        let height = (a.bottom + first.offset).min(b.bottom + second.offset)
            - (a.top + first.offset).max(b.top + second.offset);

        if width <= 0.0 || height <= 0.0 {
            return false;
        }

        let width_share = width / (a.right - a.left).min(b.right - b.left);
        let height_share = height / (a.bottom - a.top).min(b.bottom - b.top);

        if width_share <= Self::OVERLAP_SHARE || height_share <= Self::OVERLAP_SHARE {
            return false;
        }

        !(Self::is_block(a)
            && Self::is_block(b)
            && (width_share < Self::BLOCK_SEAM_SHARE || height_share < Self::BLOCK_SEAM_SHARE))
    }

    fn is_block(element: &Element) -> bool {
        matches!(element.kind, ElementKind::Glyph { character, .. } if ('\u{2580}'..='\u{259f}').contains(&character))
    }
}
