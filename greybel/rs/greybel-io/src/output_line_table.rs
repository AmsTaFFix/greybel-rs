use crate::schema::PrintOptions;

const NEW_LINE: char = '\n';

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineCursor {
    #[default]
    Blank,
    InLine,
    BelowLine,
}

impl LineCursor {
    #[must_use]
    pub fn advance(self, text: &str, options: PrintOptions) -> Self {
        if options.new_line || text.ends_with(NEW_LINE) {
            Self::BelowLine
        } else if !text.is_empty() || options.replace {
            Self::InLine
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineChange {
    Text { text: String, options: PrintOptions },
    RemoveLines { count: usize },
    ReplaceLine { index: usize, text: String },
}

/// Conversion can add line breaks without changing Grey Hack's output-line indexes.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputLineTable {
    lines: Vec<String>,
    cursor: LineCursor,
}

impl Default for OutputLineTable {
    fn default() -> Self {
        Self {
            lines: vec![String::new()],
            cursor: LineCursor::Blank,
        }
    }
}

impl OutputLineTable {
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub const fn cursor(&self) -> LineCursor {
        self.cursor
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn apply(&mut self, change: &LineChange, convert: impl Fn(&str) -> String) {
        match change {
            LineChange::Text { text, options } => self.print(text, *options, convert),
            LineChange::RemoveLines { count } => self.remove_output_lines(*count),
            LineChange::ReplaceLine { index, text } => {
                self.replace_output_line(*index, convert(text));
            }
        }
    }

    pub fn clear(&mut self) {
        self.lines = vec![String::new()];
        self.cursor = LineCursor::Blank;
    }

    pub fn remove_lines_over(&mut self, limit: usize) -> usize {
        let count = self.lines.len().saturating_sub(limit.max(1));

        self.lines.drain(..count);

        count
    }

    fn print(&mut self, text: &str, options: PrintOptions, convert: impl Fn(&str) -> String) {
        if options.replace {
            self.erase_line();
        }

        let mut parts = text.split(NEW_LINE).map(convert);

        if let (Some(first), Some(last)) = (parts.next(), self.lines.last_mut()) {
            last.push_str(&first);
        }

        self.lines.extend(parts);
        if options.new_line {
            self.lines.push(String::new());
        }

        self.cursor = self.cursor.advance(text, options);
    }

    fn output_line_count(&self) -> usize {
        match self.cursor {
            LineCursor::Blank => 0,
            LineCursor::InLine => self.lines.len(),
            LineCursor::BelowLine => self.lines.len() - 1,
        }
    }

    fn remove_output_lines(&mut self, count: usize) {
        let line_count = self.output_line_count().saturating_sub(count);

        self.lines.truncate(line_count);
        self.lines.push(String::new());
        self.cursor = if line_count == 0 {
            LineCursor::Blank
        } else {
            LineCursor::BelowLine
        };
    }

    fn replace_output_line(&mut self, index: usize, text: String) {
        let count = self.output_line_count();

        if index < count {
            self.lines[count - 1 - index] = text;
        }
    }

    fn erase_line(&mut self) {
        match self.cursor {
            LineCursor::Blank => return,
            LineCursor::BelowLine if self.lines.len() > 1 => {
                self.lines.pop();
            }
            LineCursor::InLine | LineCursor::BelowLine => {}
        }

        if let Some(last) = self.lines.last_mut() {
            last.clear();
        }
    }
}
