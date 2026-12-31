#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mapping {
    pub first: u32,
    pub last: u32,
    pub source: u32,
    pub line: u32,
}

impl Mapping {
    #[must_use]
    pub const fn new(first: u32, last: u32, source: u32, line: u32) -> Self {
        Self {
            first,
            last,
            source,
            line,
        }
    }

    pub(crate) const fn from_output_line(output_line: u32, source: u32, line: u32) -> Self {
        Self::new(output_line, output_line, source, line)
    }

    pub(crate) fn contains(&self, output_line: u32) -> bool {
        (self.first..=self.last).contains(&output_line)
    }

    pub(crate) fn translate_line(&self, output_line: u32) -> u32 {
        self.line + (output_line - self.first)
    }

    pub(crate) fn continues_at(&self, output_line: u32, source: u32, line: u32) -> bool {
        self.source == source
            && self.last + 1 == output_line
            && self.translate_line(self.last) + 1 == line
    }

    pub(crate) fn slice_before(&self, output_line: u32) -> Option<Self> {
        (self.first < output_line).then(|| Self {
            last: self.last.min(output_line - 1),
            ..*self
        })
    }

    pub(crate) fn slice_after(&self, output_line: u32) -> Option<Self> {
        (self.last > output_line).then(|| {
            let first = self.first.max(output_line + 1);

            Self {
                first,
                line: self.translate_line(first),
                ..*self
            }
        })
    }

    pub(crate) fn shift_down(&self, lines: u32) -> Self {
        Self {
            first: self.first + lines,
            last: self.last + lines,
            ..*self
        }
    }
}
