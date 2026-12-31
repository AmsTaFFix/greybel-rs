use std::fmt::Write as _;

use greybel_terminal_extension::SceneModel;

use super::command_log::CommandLog;

#[derive(Debug, Clone, Default)]
pub struct ExtensionUse {
    pub has_command_lines: bool,
    pub memory_bytes: usize,
    pub overfull_update_count: usize,
    pub command_log: CommandLog,
}

impl ExtensionUse {
    const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;

    pub fn record_text(&mut self, text: &str) -> usize {
        let show_count = self.command_log.count(CommandLog::SHOW);

        self.has_command_lines = true;
        self.command_log.record_text(text);

        self.command_log.count(CommandLog::SHOW) - show_count
    }

    pub fn record_model_failures(&mut self, failures: Vec<String>) {
        if !failures.is_empty() {
            self.command_log.record_model_failures(failures);
        }
    }

    pub fn format(&self) -> String {
        if !self.has_command_lines {
            return String::new();
        }

        #[expect(
            clippy::cast_precision_loss,
            reason = "Byte counts up to 64 MiB are exact in f64"
        )]
        let mut text = format!(
            "\nImages and scene: {:.1} MB of {:.1} MB at the end (an image uses 5 bytes per pixel for its palette \
             indices and texture, 1 more once it has an index of 256 or more and 1 more once a shaded drawing drew \
             into it, plus 8 per pixel of a translucent color; the scene 4 per pixel and a tile map 2 per tile; Grey \
             Hack's message hook has the same limit).",
            self.memory_bytes as f64 / Self::BYTES_PER_MEGABYTE,
            SceneModel::MEMORY_LIMIT as f64 / Self::BYTES_PER_MEGABYTE
        );

        if self.overfull_update_count > 0 {
            let _ = write!(
                text,
                "\nTerminal updates over Grey Hack's 160,000 characters that contained command lines: {}. Grey Hack drops \
                 the oldest lines of such an update, command lines included, so their drawing never happens; `wait` \
                 between large prints, as `greybel.flush` does past `greybel.UPDATE_LIMIT` characters of queued \
                 commands.",
                self.overfull_update_count
            );
        }

        text
    }
}
