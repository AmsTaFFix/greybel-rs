use std::fmt;
use std::ops::RangeInclusive;

use super::style_list::StyleList;

#[derive(Clone, PartialEq)]
pub(crate) enum DiagnosticKind {
    RowCount {
        rows: usize,
        explicit_breaks: usize,
        wraps: usize,
    },
    RightEdge {
        distance: f32,
    },
    LeftEdge {
        distance: f32,
    },
    Overlap {
        underlay: String,
        overlay: String,
        pairs: usize,
    },
    LiteralTag {
        tag: String,
    },
    SizeCap {
        tag: String,
        size: f32,
        cap: f32,
    },
    FontUnavailable {
        character: char,
    },
    ExcessHeight {
        extra_height: f32,
        actual_height: f32,
        base_height: f32,
        is_overflow: bool,
    },
    ShortHeight {
        content_height: f32,
        rows: u16,
        row_height: f32,
        minimum_height: f32,
    },
    LineOverlap {
        earlier_line: usize,
        pairs: usize,
    },
}

pub(crate) struct LineDiagnostic {
    lines: Vec<RangeInclusive<usize>>,
    kind: DiagnosticKind,
}

impl LineDiagnostic {
    const RANGE_LIMIT: usize = 6;

    pub(crate) fn new(line: usize, kind: DiagnosticKind) -> Self {
        Self {
            lines: vec![RangeInclusive::new(line, line)],
            kind,
        }
    }

    pub(crate) fn merge_all(diagnostics: Vec<Self>) -> Vec<Self> {
        let mut result: Vec<Self> = Vec::new();

        for diagnostic in diagnostics {
            let Some(previous) = result
                .iter_mut()
                .find(|previous| previous.kind == diagnostic.kind)
            else {
                result.push(diagnostic);
                continue;
            };

            for range in diagnostic.lines {
                match previous.lines.last_mut() {
                    Some(last) if last.end().checked_add(1) == Some(*range.start()) => {
                        *last = *last.start()..=*range.end();
                    }
                    Some(last) if last.contains(range.start()) => {
                        *last = *last.start()..=(*last.end()).max(*range.end());
                    }
                    _ => previous.lines.push(range),
                }
            }
        }

        result
    }

    pub(crate) fn is_line_overlap(&self) -> bool {
        matches!(self.kind, DiagnosticKind::LineOverlap { .. })
    }

    fn write_subject(
        formatter: &mut fmt::Formatter<'_>,
        lines: &[RangeInclusive<usize>],
    ) -> fmt::Result {
        let line_count: usize = lines
            .iter()
            .map(|range| range.end() - range.start() + 1)
            .sum();

        formatter.write_str(if line_count == 1 { "Line " } else { "Lines " })?;

        for (index, range) in lines.iter().take(Self::RANGE_LIMIT).enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }

            if range.start() == range.end() {
                write!(formatter, "{}", range.start())?;
            } else {
                write!(formatter, "{} to {}", range.start(), range.end())?;
            }
        }

        if lines.len() > Self::RANGE_LIMIT {
            let other_count: usize = lines[Self::RANGE_LIMIT..]
                .iter()
                .map(|range| range.end() - range.start() + 1)
                .sum();

            write!(formatter, " and {other_count} more")?;
        }

        Ok(())
    }
}

impl fmt::Display for LineDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        Self::write_subject(formatter, &self.lines)?;

        match &self.kind {
            DiagnosticKind::RowCount {
                rows,
                explicit_breaks,
                wraps,
            } => match (explicit_breaks, wraps) {
                (0, 0) => write!(formatter, ": row count {rows}."),
                (_, 0) => write!(
                    formatter,
                    ": row count {rows}; explicit row breaks {explicit_breaks}."
                ),
                (0, _) => write!(formatter, ": row count {rows}; wraps {wraps}."),
                (_, _) => write!(
                    formatter,
                    ": row count {rows}; explicit row breaks {explicit_breaks}; wraps {wraps}."
                ),
            },
            DiagnosticKind::RightEdge { distance } => {
                write!(formatter, ": right edge overflow {} px.", distance.ceil())
            }
            DiagnosticKind::LeftEdge { distance } => {
                write!(formatter, ": left edge overflow {} px.", distance.ceil())
            }
            DiagnosticKind::Overlap {
                underlay,
                overlay,
                pairs,
            } => write!(
                formatter,
                ": {overlay} over {underlay}; overlapping glyph pairs {pairs}."
            ),
            DiagnosticKind::LiteralTag { tag } => {
                write!(formatter, ": TextMesh Pro shows `{tag}` as text.")
            }
            DiagnosticKind::SizeCap { tag, size, cap } => write!(
                formatter,
                ": `{tag}` size {}; Grey Hack size cap {}.",
                StyleList::format_number(*size),
                StyleList::format_number(*cap)
            ),
            DiagnosticKind::FontUnavailable { character } => write!(
                formatter,
                ": '{character}' is drawn by Grey Hack from a font the simulator doesn't include; the simulator shows '?'."
            ),
            DiagnosticKind::ExcessHeight {
                extra_height,
                actual_height,
                base_height,
                is_overflow,
            } => write!(
                formatter,
                ": vertical offsets add {} px; height {} px, {} px without them{}.",
                StyleList::format_number(*extra_height),
                StyleList::format_number(*actual_height),
                StyleList::format_number(*base_height),
                if *is_overflow {
                    "; the added height scrolls the window"
                } else {
                    ""
                }
            ),
            DiagnosticKind::ShortHeight {
                content_height,
                rows,
                row_height,
                minimum_height,
            } => {
                let gap = minimum_height - content_height;
                let fill_rows = f32::from(*rows) + (gap / row_height).ceil();

                write!(
                    formatter,
                    ": drawn height {} px; Grey Hack minimum line height {} px; gap {} px; fill row count {fill_rows} at \
                     row height {} px, each with a visible character.",
                    StyleList::format_number(*content_height),
                    StyleList::format_number(*minimum_height),
                    StyleList::format_number(gap),
                    StyleList::format_number(*row_height)
                )
            }
            DiagnosticKind::LineOverlap {
                earlier_line,
                pairs,
            } => write!(
                formatter,
                ": glyphs over line {earlier_line}; overlapping glyph pairs {pairs}."
            ),
        }
    }
}
