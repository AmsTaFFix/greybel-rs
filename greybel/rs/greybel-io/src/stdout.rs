use std::time::Duration;

use greybel_terminal_extension::TransactionResult;

use crate::schema::{PrintOptions, TerminalUpdate};

impl PrintOptions {
    pub const OPEN_LINE: Self = Self {
        new_line: false,
        replace: false,
    };
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            new_line: true,
            replace: false,
        }
    }
}

pub trait Stdout {
    fn print(&self, text: &str, options: PrintOptions);

    fn print_revision(&self, text: &str, _original: &str, options: PrintOptions) {
        self.print(text, options);
    }

    fn print_batch(&self, lines: &[String], original: Option<&str>, is_replacement: bool) {
        if is_replacement {
            self.clear();
        }

        let text = lines.join("\n");

        match original {
            Some(original) => self.print_revision(&text, original, PrintOptions::default()),
            None => self.print(&text, PrintOptions::default()),
        }

        self.flush();
    }

    fn clear(&self);

    fn flush(&self) {}

    fn end_update(&self, _update: TerminalUpdate) {
        self.flush();
    }

    fn flush_if_due(&self) {}

    /// Grey Hack spaces script-window updates 200 ms apart.
    fn pause(&self) -> Option<Duration> {
        None
    }

    fn has_output_batch(&self) -> bool {
        false
    }

    fn start_wait(&self) {}

    fn finish_wait(&self) {}

    /// The message hook reports work and ends terminal updates with game frames.
    fn use_game_frames(&self) {}

    fn report_work(&self, _work: Duration) {}

    fn report_output_limit(&self, _discarded_units: usize) {}

    fn report_transaction(&self, _result: &TransactionResult) {}
}
