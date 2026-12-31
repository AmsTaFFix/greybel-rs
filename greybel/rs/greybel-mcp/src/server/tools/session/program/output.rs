use crate::server::program::{ScreenPosition, TerminalText};

#[derive(Default)]
pub(super) struct OutputCursor {
    end: ScreenPosition,
}

impl OutputCursor {
    pub(super) fn take_new_output(&mut self, screen: &TerminalText) -> String {
        let section = match screen.text_after(self.end) {
            Some(new) if new.trim().is_empty() => String::new(),
            Some(new) => match screen.line_gap_after(self.end) {
                0 => format!("\n\nPrinted:\n{}", new.trim_start_matches('\n')),
                gap => format!(
                    "\n\nPrinted ({gap} earlier lines are no longer in the terminal):\n{}",
                    new.trim_start_matches('\n')
                ),
            },
            None => format!(
                "\n\nThe terminal was cleared or rewritten; it shows:\n{}",
                screen.text()
            ),
        };

        self.end = screen.end();

        section
    }

    pub(super) fn has_new_output_match(&self, screen: &TerminalText, text: &str) -> bool {
        screen
            .text_after(self.end)
            .unwrap_or_else(|| screen.text())
            .contains(text)
    }
}
