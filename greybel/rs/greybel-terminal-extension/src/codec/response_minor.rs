use crate::CommandBatch;

/// The schema minor of a program's responses and snapshots: the header minor of its last request line that the
/// terminal reads, as the program's codec reads only its own minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponseMinor {
    newest: u16,
    minor: u16,
}

impl ResponseMinor {
    /// For a terminal that reads lines up to minor `newest`; until a request line, responses use `newest`.
    #[must_use]
    pub const fn new(newest: u16) -> Self {
        Self {
            newest,
            minor: newest,
        }
    }

    #[must_use]
    pub const fn newest(self) -> u16 {
        self.newest
    }

    #[must_use]
    pub const fn minor(self) -> u16 {
        self.minor
    }

    /// A line of a newer minor than the terminal reads retains the previous minor.
    pub fn read_line(&mut self, line: &str) {
        if let Some(minor) = CommandBatch::read_minor(line).filter(|minor| *minor <= self.newest) {
            self.minor = minor;
        }
    }

    pub fn reset(&mut self) {
        self.minor = self.newest;
    }
}

impl Default for ResponseMinor {
    fn default() -> Self {
        Self::new(CommandBatch::MINOR)
    }
}
