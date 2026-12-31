mod diagnostic;
mod layout_check;
mod line_overlap_check;
mod overlap_exemption;
mod style_list;

use std::fmt::Write as _;

use diagnostic::{DiagnosticKind, LineDiagnostic};
use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME, TEXT_ASSETS, TerminalText};
use layout_check::LayoutCheck;
use line_overlap_check::LineOverlapCheck;
pub use overlap_exemption::OverlapExemption;
use style_list::StyleList;
use text_mesh_core::{
    LayoutChange, LineHeight, LineSplitRule, Run, TagIssueKind, TerminalOutput, TextComponent,
};

use crate::view::{TerminalView, ViewLine};

pub struct TerminalReport {
    view: TerminalView,
    rich_lines: Vec<String>,
    split_rule: LineSplitRule,
    overlap_exemption: OverlapExemption,
    overlap_glyphs: Vec<char>,
}

struct LineMeasurement {
    content_height: f32,
    visible_characters: usize,
    tag_characters: usize,
}

struct RowMeasurement {
    top: f32,
    baseline: f32,
    content_top: Option<f32>,
    content_bottom: Option<f32>,
}

impl RowMeasurement {
    fn new(line: &ViewLine, row: usize, offset: f32) -> Self {
        let metrics = line.layout().lines.get(row);
        let mut content_top: Option<f32> = None;
        let mut content_bottom: Option<f32> = None;

        for (top, bottom) in line
            .layout()
            .elements
            .iter()
            .filter(|element| element.line == row)
            .filter_map(ViewLine::find_content_extent)
        {
            content_top = Some(content_top.map_or(top, |content_top| content_top.min(top)));
            content_bottom =
                Some(content_bottom.map_or(bottom, |content_bottom| content_bottom.max(bottom)));
        }

        Self {
            top: offset + metrics.map_or(0.0, |row| row.ascender),
            baseline: offset + metrics.map_or(0.0, |row| row.baseline),
            content_top: content_top.map(|top| top + offset),
            content_bottom: content_bottom.map(|bottom| bottom + offset),
        }
    }
}

impl LineMeasurement {
    fn new(line: &ViewLine, component: &TextComponent) -> Self {
        let visible_characters = component
            .parse(line.text())
            .runs
            .iter()
            .map(|run| match run {
                Run::Text { text, .. } => text.encode_utf16().count(),
                Run::Sprite { .. } => 1,
                _ => 0,
            })
            .sum::<usize>();

        Self {
            content_height: line.content_height(),
            visible_characters,
            tag_characters: line
                .text()
                .encode_utf16()
                .count()
                .saturating_sub(visible_characters),
        }
    }
}

impl TerminalReport {
    const DIAGNOSTIC_LIMIT: usize = 60;
    const GEOMETRY_LINE_LIMIT: usize = 80;
    const LINE_OVERLAP_EXPLANATION: &str = "Glyphs over another terminal line: Grey Hack stacks separate terminal \
                                            lines in the order its terminal list created or reused them, which \
                                            changes between frames, so either line can be on top; put overlapping \
                                            text in one printed line.";
    const OVERFLOW_TOLERANCE: f32 = 0.05;
    const STYLE_LINE_LIMIT: usize = 150;

    #[must_use]
    pub fn new(rich_lines: &[String], split_rule: LineSplitRule, width: f32, height: f32) -> Self {
        let mut view = TerminalView::new(width, height);

        view.set_split_rule(split_rule);
        view.set_text(&rich_lines.join("\n"));

        Self {
            view,
            rich_lines: rich_lines.to_vec(),
            split_rule,
            overlap_exemption: OverlapExemption::None,
            overlap_glyphs: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_overlap_exemption(mut self, exemption: OverlapExemption) -> Self {
        self.overlap_exemption = exemption;

        self
    }

    /// Glyphs drawn over others on purpose: overlap diagnostics omit pairs with one of them.
    #[must_use]
    pub fn with_overlap_glyphs(mut self, glyphs: Vec<char>) -> Self {
        self.overlap_glyphs = glyphs;

        self
    }

    #[must_use]
    pub const fn view(&self) -> &TerminalView {
        &self.view
    }

    #[must_use]
    pub fn geometry(&self) -> String {
        let mut text = "Top is the viewport y at the current scroll position; heights include Grey Hack's 24 px \
                        minimum. Each row lists its layout top, baseline and the drawn bounds of its glyphs and marks."
            .to_owned();

        let component = TERMINAL_THEME.create_component(&TEXT_ASSETS);
        let lines = self.view.lines();

        for (index, line) in lines.iter().enumerate().take(Self::GEOMETRY_LINE_LIMIT) {
            let measurement = LineMeasurement::new(line, &component);
            let _ = write!(
                text,
                "\n{}: top={}px height={}px rows={} drawn height={}px visible characters={} tag characters={}",
                index + 1,
                StyleList::format_number(line.top() - self.view.scroll()),
                StyleList::format_number(line.layout().height),
                line.layout().lines.len().max(1),
                StyleList::format_number(measurement.content_height),
                measurement.visible_characters,
                measurement.tag_characters
            );

            let offset = line.top() - self.view.scroll();
            let row_count = line.layout().lines.len().max(1);
            let next_line_top = lines
                .get(index + 1)
                .map(|next| next.top() - self.view.scroll());

            for row in 0..row_count {
                let measurement = RowMeasurement::new(line, row, offset);
                let next_top = if row + 1 < row_count {
                    Some(RowMeasurement::new(line, row + 1, offset).top)
                } else {
                    next_line_top
                };
                let _ = write!(
                    text,
                    "\n  row {}: top={}px baseline={}px",
                    row + 1,
                    StyleList::format_number(measurement.top),
                    StyleList::format_number(measurement.baseline)
                );

                match (measurement.content_top, measurement.content_bottom) {
                    (Some(top), Some(bottom)) => {
                        let _ = write!(
                            text,
                            " drawn top={}px bottom={}px",
                            StyleList::format_number(top),
                            StyleList::format_number(bottom)
                        );

                        if let Some(next_top) = next_top
                            && next_top > measurement.top
                            && bottom - next_top > Self::OVERFLOW_TOLERANCE
                        {
                            let _ = write!(
                                text,
                                " (glyphs reach {}px into the next row)",
                                StyleList::format_number(bottom - next_top)
                            );
                        }
                    }
                    _ => text.push_str(" drawn=empty"),
                }
            }
        }

        if lines.len() > Self::GEOMETRY_LINE_LIMIT {
            let _ = write!(
                text,
                "\n{} more terminal lines.",
                lines.len() - Self::GEOMETRY_LINE_LIMIT
            );
        }

        text
    }

    #[must_use]
    pub fn line_table(&self) -> String {
        let mut view_lines = self.view.lines().iter();
        let mut text = format!(
            "Printed line: visible characters (of {}), tag characters (of {}), terminal lines, rows, height. Diagnostics \
             number terminal lines, which Grey Hack makes by splitting long printed lines.",
            TerminalOutput::VISIBLE_UNIT_LIMIT,
            TerminalOutput::TAG_UNIT_LIMIT
        );
        let printed_lines: Vec<&str> = self
            .rich_lines
            .iter()
            .flat_map(|line| line.split('\n'))
            .collect();

        for (index, line) in printed_lines.iter().enumerate() {
            let output = TerminalOutput::new(line).with_split_rule(self.split_rule);
            let units = output
                .measure_lines()
                .into_iter()
                .next()
                .unwrap_or_default();
            let terminal_lines: Vec<&ViewLine> =
                view_lines.by_ref().take(output.lines().len()).collect();
            let rows: usize = terminal_lines
                .iter()
                .map(|line| line.layout().lines.len().max(1))
                .sum();
            let height: f32 = terminal_lines.iter().map(|line| line.layout().height).sum();

            if index < Self::GEOMETRY_LINE_LIMIT {
                let _ = write!(
                    text,
                    "\n{}: {} visible, {} tags, {} terminal lines, {rows} rows, {} px",
                    index + 1,
                    units.visible,
                    units.tags,
                    terminal_lines.len(),
                    StyleList::format_number(height)
                );
            }
        }

        if printed_lines.len() > Self::GEOMETRY_LINE_LIMIT {
            let _ = write!(
                text,
                "\n{} more printed lines.",
                printed_lines.len() - Self::GEOMETRY_LINE_LIMIT
            );
        }

        text
    }

    #[must_use]
    pub fn styles(&self) -> String {
        let list = StyleList::new(TERMINAL_THEME.create_component(&TEXT_ASSETS));
        let entries: Vec<String> = self
            .view
            .lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                list.describe(line.text())
                    .map(|text| format!("{}: {text}", index + 1))
            })
            .collect();
        let mut text = format!(
            "Unlisted lines are plain {} at {}px. Runs are separated by `|`: quoted text with the styles that \
             differ from plain text, and layout tags where they start (`line-height=14px`) and end \
             (`/line-height`).",
            StyleList::format_color(TERMINAL_THEME.text),
            StyleList::format_number(TERMINAL_THEME.font_size)
        );

        for entry in entries.iter().take(Self::STYLE_LINE_LIMIT) {
            text.push('\n');
            text.push_str(entry);
        }

        if entries.len() > Self::STYLE_LINE_LIMIT {
            let _ = write!(
                text,
                "\n... and {} more lines with markup.",
                entries.len() - Self::STYLE_LINE_LIMIT
            );
        }

        text
    }

    #[must_use]
    pub fn summary(&self) -> String {
        let component = TERMINAL_THEME.create_component(&TEXT_ASSETS);
        let lines = self.view.lines();
        let rows: usize = lines
            .iter()
            .map(|line| line.layout().lines.len().max(1))
            .sum();
        let (max_visible_characters, max_tag_characters) = self
            .rich_lines
            .iter()
            .flat_map(|line| TerminalOutput::new(line).measure_lines())
            .fold((0, 0), |(max_visible, max_tags), units| {
                (max_visible.max(units.visible), max_tags.max(units.tags))
            });
        let total_characters: usize = self
            .rich_lines
            .iter()
            .map(|line| line.encode_utf16().count())
            .sum();

        let (visible_share, tag_share) = match self.split_rule {
            LineSplitRule::Game => (
                Self::format_share(max_visible_characters, TerminalOutput::VISIBLE_UNIT_LIMIT),
                Self::format_share(max_tag_characters, TerminalOutput::TAG_UNIT_LIMIT),
            ),
            LineSplitRule::Limits(_) => (String::new(), String::new()),
        };
        let mut text = format!(
            "{} printed lines, shown as {} terminal lines in {rows} rows. The widest printed line \
             has {max_visible_characters} visible characters{visible_share}; the most tag characters in one printed \
             line are {max_tag_characters}{tag_share}; {total_characters} characters in total.",
            self.rich_lines.len(),
            lines.len()
        );

        for diagnostic in Self::limit_diagnostics(Self::format_diagnostics(
            self.collect_short_line_diagnostics(&component),
        )) {
            let _ = write!(text, "\n{diagnostic}");
        }

        text
    }

    fn collect_short_line_diagnostics(&self, component: &TextComponent) -> Vec<LineDiagnostic> {
        let minimum_height = TERMINAL_TEXT.frame.item_min_height;

        self.view
            .lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                if self.overlap_exemption.contains(index + 1)
                    && Self::is_overlay_line(component, line.text())
                {
                    return None;
                }

                let layout = line.layout();
                let rows = u16::try_from(layout.lines.len().max(1)).unwrap_or(u16::MAX);
                let row_count = f32::from(rows);
                let content_height = LineMeasurement::new(line, component).content_height;
                let layout_height = Self::resolve_fixed_line_height(component, line.text())
                    .map_or(layout.preferred_height, |height| height * row_count);
                let row_height = layout_height / row_count;

                if content_height + 0.05 >= minimum_height || row_height <= 0.0 {
                    return None;
                }

                Some(LineDiagnostic::new(
                    index + 1,
                    DiagnosticKind::ShortHeight {
                        content_height,
                        rows,
                        row_height,
                        minimum_height,
                    },
                ))
            })
            .collect()
    }

    fn collect_excess_height_diagnostics(&self) -> Vec<LineDiagnostic> {
        let scroll_end = (self.view.content_height() - self.view.height()).max(0.0);

        self.view
            .lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let actual_height = line.layout().height;
                let base_height = self.view.measure_height_without_vertical_offsets(line);
                let extra_height = actual_height - base_height;

                if extra_height <= 0.05 {
                    return None;
                }

                Some(LineDiagnostic::new(
                    index + 1,
                    DiagnosticKind::ExcessHeight {
                        extra_height,
                        actual_height,
                        base_height,
                        is_overflow: scroll_end > 0.05,
                    },
                ))
            })
            .collect()
    }

    fn is_overlay_line(component: &TextComponent, text: &str) -> bool {
        Self::has_negative_line_height(component, text)
            || component.parse(text).has_vertical_offsets()
    }

    fn has_negative_line_height(component: &TextComponent, text: &str) -> bool {
        component.parse(text).runs.iter().any(|run| {
            matches!(
                run,
                Run::Layout(LayoutChange::LineHeight(LineHeight::Pixels(value)))
                    if *value < 0.0
            ) || matches!(
                run,
                Run::Layout(LayoutChange::LineHeight(LineHeight::Percentage { value, .. }))
                    if *value < 0.0
            )
        })
    }

    fn resolve_fixed_line_height(component: &TextComponent, text: &str) -> Option<f32> {
        let mut height: Option<f32> = None;
        let mut is_at_start = true;
        let mut is_uniform = true;

        for run in component.parse(text).runs {
            match run {
                Run::Layout(LayoutChange::LineHeight(LineHeight::Pixels(value))) => {
                    if (height.is_none() && !is_at_start)
                        || height.is_some_and(|height| height.to_bits() != value.to_bits())
                    {
                        is_uniform = false;
                    }

                    height = Some(value);
                }
                Run::Layout(LayoutChange::LineHeight(_) | LayoutChange::LineHeightEnd) => {
                    is_uniform = false;
                }
                Run::Text { text, .. } if !text.is_empty() => is_at_start = false,
                Run::Sprite { .. } | Run::LineBreak => is_at_start = false,
                _ => {}
            }
        }

        if is_uniform { height } else { None }
    }

    #[must_use]
    pub fn diagnostics(&self) -> Vec<String> {
        let mut diagnostics = Vec::new();

        diagnostics.extend(self.resolve_window_diagnostic());
        diagnostics.extend(self.collect_split_diagnostics());

        let mut line_diagnostics = self.collect_excess_height_diagnostics();

        for (index, line) in self.view.lines().iter().enumerate() {
            let number = index + 1;

            line_diagnostics.extend(
                LayoutCheck::new(
                    line.layout(),
                    TERMINAL_TEXT.frame.padding,
                    &self.overlap_glyphs,
                )
                .diagnostics(!self.overlap_exemption.contains(number))
                .into_iter()
                .map(|kind| LineDiagnostic::new(number, kind)),
            );
            line_diagnostics.extend(Self::collect_tag_diagnostics(number, line.text()));
            line_diagnostics.extend(Self::collect_font_diagnostics(
                number,
                &TERMINAL_THEME.create_component(&TEXT_ASSETS),
                line.text(),
            ));
        }

        line_diagnostics.extend(
            LineOverlapCheck::new(self.view.lines(), &self.overlap_glyphs)
                .diagnostics(&self.overlap_exemption),
        );
        diagnostics.extend(Self::format_diagnostics(line_diagnostics));

        Self::limit_diagnostics(diagnostics)
    }

    #[must_use]
    pub fn tag_diagnostics(rich_lines: &[String], split_rule: LineSplitRule) -> Vec<String> {
        let diagnostics = rich_lines
            .iter()
            .flat_map(|line| {
                TerminalOutput::new(line)
                    .with_split_rule(split_rule)
                    .lines()
            })
            .enumerate()
            .flat_map(|(index, line)| Self::collect_tag_diagnostics(index + 1, &line))
            .collect();

        Self::limit_diagnostics(Self::format_diagnostics(diagnostics))
    }

    fn collect_font_diagnostics(
        number: usize,
        component: &TextComponent,
        text: &str,
    ) -> Vec<LineDiagnostic> {
        let mut diagnostics = Vec::new();

        for run in component.parse(text).runs {
            let Run::Text { text, .. } = run else {
                continue;
            };

            for character in text.chars() {
                if TerminalText::uses_unavailable_font(character)
                    && TERMINAL_TEXT
                        .font_set
                        .glyph(TERMINAL_TEXT.font_set.primary, character)
                        .is_none()
                {
                    diagnostics.push(LineDiagnostic::new(
                        number,
                        DiagnosticKind::FontUnavailable { character },
                    ));
                }
            }
        }

        diagnostics
    }

    fn collect_tag_diagnostics(number: usize, text: &str) -> Vec<LineDiagnostic> {
        TERMINAL_THEME
            .create_component(&TEXT_ASSETS)
            .inspect(text)
            .issues
            .into_iter()
            .map(|issue| {
                let kind = match issue.kind {
                    TagIssueKind::Literal => DiagnosticKind::LiteralTag { tag: issue.tag },
                    TagIssueKind::SizeOverCap { size, cap } => DiagnosticKind::SizeCap {
                        tag: issue.tag,
                        size,
                        cap,
                    },
                };

                LineDiagnostic::new(number, kind)
            })
            .collect()
    }

    fn format_diagnostics(diagnostics: Vec<LineDiagnostic>) -> Vec<String> {
        let diagnostic_list = LineDiagnostic::merge_all(diagnostics);
        let explanation = diagnostic_list
            .iter()
            .any(LineDiagnostic::is_line_overlap)
            .then(|| Self::LINE_OVERLAP_EXPLANATION.to_owned());

        explanation
            .into_iter()
            .chain(
                diagnostic_list
                    .into_iter()
                    .map(|diagnostic| diagnostic.to_string()),
            )
            .collect()
    }

    fn limit_diagnostics(mut diagnostics: Vec<String>) -> Vec<String> {
        if diagnostics.len() > Self::DIAGNOSTIC_LIMIT {
            let excess_count = diagnostics.len() - Self::DIAGNOSTIC_LIMIT;

            diagnostics.truncate(Self::DIAGNOSTIC_LIMIT);
            diagnostics.push(format!("... and {excess_count} more diagnostics."));
        }

        diagnostics
    }

    fn resolve_window_diagnostic(&self) -> Option<String> {
        let view = &self.view;
        let lines = view.lines();
        let (top, bottom) = (view.scroll(), view.scroll() + view.height());
        let visible_lines: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.top() + line.layout().height > top && line.top() < bottom)
            .map(|(index, _)| index + 1)
            .collect();

        match (visible_lines.first(), visible_lines.last()) {
            (Some(&first), Some(&last)) if last - first + 1 < lines.len() => Some(format!(
                "The {} × {} window shows lines {first}–{last} of {}; the others are scrolled out of view.",
                StyleList::format_number(view.width()),
                StyleList::format_number(view.height()),
                lines.len()
            )),
            _ => None,
        }
    }

    fn format_share(count: usize, limit: usize) -> String {
        format!(
            " ({}% of the {limit} allowed before Grey Hack splits a line)",
            count * 100 / limit
        )
    }

    fn collect_split_diagnostics(&self) -> Vec<String> {
        let mut diagnostics = Vec::new();
        let mut first = 1;
        let mut printed_line = 0;
        let limit = match self.split_rule {
            LineSplitRule::Game => "Grey Hack's line length limit",
            LineSplitRule::Limits(_) => "the lineLimits setting",
        };

        for line in self.rich_lines.iter().flat_map(|line| line.split('\n')) {
            let count = TerminalOutput::new(line)
                .with_split_rule(self.split_rule)
                .lines()
                .len();

            printed_line += 1;

            if count > 1 {
                diagnostics.push(format!(
                    "Terminal lines {first}–{} are printed line {printed_line} of {} characters, split by {limit}.",
                    first + count - 1,
                    line.encode_utf16().count()
                ));
            }

            first += count;
        }

        diagnostics
    }
}
