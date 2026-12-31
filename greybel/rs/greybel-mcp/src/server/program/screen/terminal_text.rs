use std::sync::Arc;

use greybel_io::{LineChange, OutputLineTable, PrintOptions, TextScreen};
use greybel_terminal_extension::CommandBatch;
use greyhack_terminal_text::{LineSplitRule, render_plain_text};
use tokio::sync::Notify;

pub struct TerminalText {
    pub plain: OutputLineTable,
    pub rich: TextScreen,
    split_rule: LineSplitRule,
    line_offset: usize,
    /// Counts clears and line replacements, after which earlier positions no longer address the text.
    revision: u64,
    changes: Option<Arc<Notify>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenPosition {
    revision: u64,
    /// Line number counted from the first line ever printed, removed ones included.
    line: usize,
    column: usize,
}

impl TerminalText {
    pub const LINE_LIMIT: usize = 10_000;

    pub fn new(split_rule: LineSplitRule) -> Self {
        Self {
            plain: OutputLineTable::default(),
            rich: TextScreen::default(),
            split_rule,
            line_offset: 0,
            revision: 0,
            changes: None,
        }
    }

    pub fn notify_changes_to(&mut self, changes: Arc<Notify>) {
        self.changes = Some(changes);
    }

    pub const fn line_offset(&self) -> usize {
        self.line_offset
    }

    pub fn end(&self) -> ScreenPosition {
        let lines = self.plain.lines();

        ScreenPosition {
            revision: self.revision,
            line: self.line_offset + lines.len() - 1,
            column: lines.last().map_or(0, String::len),
        }
    }

    pub fn text(&self) -> String {
        self.plain.text()
    }

    pub fn clock_text(&self) -> Option<String> {
        if self.rich.is_extension_active() {
            let text = self.plain.text();

            return (!text.is_empty()).then_some(text);
        }

        let lines: Vec<&str> = self
            .plain
            .lines()
            .iter()
            .filter(|line| !CommandBatch::is_line(line))
            .map(String::as_str)
            .collect();
        let has_program_output = lines.iter().any(|line| !line.is_empty());

        has_program_output.then(|| lines.join("\n"))
    }

    pub fn has_scene_frame(&self) -> bool {
        self.rich.is_extension_active() && self.rich.scene_model().region_layout().scene.is_some()
    }

    /// `None` if a clear or line replacement invalidated `position`.
    pub fn text_after(&self, position: ScreenPosition) -> Option<String> {
        if position.revision != self.revision {
            return None;
        }

        let lines = self.plain.lines();
        let (index, column) = match position.line.checked_sub(self.line_offset) {
            Some(index) => (index, position.column),
            None => (0, 0),
        };
        let mut text = lines.get(index)?.get(column..)?.to_owned();

        for line in &lines[index + 1..] {
            text.push('\n');
            text.push_str(line);
        }

        Some(text)
    }

    pub const fn line_gap_after(&self, position: ScreenPosition) -> usize {
        self.line_offset.saturating_sub(position.line)
    }

    pub fn print(&mut self, text: &str, options: PrintOptions) -> Vec<String> {
        let split_rule = self.split_rule;
        let is_vanilla = !self.rich.is_extension_active();

        self.show(text, options, |line| {
            if is_vanilla {
                render_plain_text(&CommandBatch::remove_prompt_line(line), split_rule)
            } else {
                render_plain_text(line, split_rule)
            }
        })
    }

    pub fn print_echo(&mut self, text: &str) -> Vec<String> {
        self.show(text, PrintOptions::default(), str::to_owned)
    }

    fn show(
        &mut self,
        text: &str,
        options: PrintOptions,
        convert: impl Fn(&str) -> String,
    ) -> Vec<String> {
        let changes = self.rich.print(text, options);
        let failures = self.rich.take_hidden_failures();

        if options.replace
            || changes
                .iter()
                .any(|change| !matches!(change, LineChange::Text { .. }))
        {
            self.revision += 1;
        }

        for change in &changes {
            self.plain.apply(change, &convert);
        }

        self.limit_lines();

        failures
    }

    pub fn clear(&mut self) {
        self.plain.clear();
        self.rich.clear();
        self.revision += 1;
        self.notify();
    }

    fn limit_lines(&mut self) {
        self.line_offset += self.plain.remove_lines_over(Self::LINE_LIMIT);
        self.rich.remove_lines_over(Self::LINE_LIMIT);
        self.notify();
    }

    fn notify(&self) {
        if let Some(changes) = &self.changes {
            changes.notify_waiters();
        }
    }
}
