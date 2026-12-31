/// `Hello` starts numbering at 1; prompts without a request and program end stop sequence checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineSequence {
    next: Option<u32>,
}

impl LineSequence {
    #[must_use]
    pub const fn new() -> Self {
        Self { next: None }
    }

    pub fn start(&mut self) {
        self.next = Some(1);
    }

    pub fn end(&mut self) {
        self.next = None;
    }

    /// The count of missing lines before a line numbered `sequence`, which the terminal runs either way. A higher
    /// number than expected misses the numbers between; a lower one, which ordered delivery can't cause, counts as one
    /// missing line. The next expected number follows `sequence`. 0 is an unnumbered line and changes nothing.
    pub fn read(&mut self, sequence: u32) -> u32 {
        let Some(next) = self.next.filter(|_| sequence > 0) else {
            return 0;
        };

        self.next = Some(sequence.saturating_add(1));

        if sequence >= next { sequence - next } else { 1 }
    }
}
