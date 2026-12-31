#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineSplitRule {
    #[default]
    Game,
    Limits(LineLimits),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineLimits {
    pub text_per_line: usize,
    pub tags_per_line: Option<usize>,
}

impl LineLimits {
    pub const BEFORE_TAG_LIMIT: Self = Self {
        text_per_line: 256,
        tags_per_line: None,
    };

    #[must_use]
    pub fn new(text_per_line: usize, tags_per_line: Option<usize>) -> Self {
        Self {
            text_per_line: text_per_line.max(1),
            tags_per_line,
        }
    }
}

/// UTF-16 units of one line as Grey Hack counts them for its split limits: everything between `<` and `>` is a tag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineUnitCount {
    pub visible: usize,
    pub tags: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct TerminalOutput<'a> {
    text: &'a str,
    split_rule: LineSplitRule,
}

impl<'a> TerminalOutput<'a> {
    const CHUNK: usize = 180;
    const TAG_HEAVY_CHUNK: usize = 900;
    /// Tag UTF-16 units Grey Hack allows in a line before it splits the line.
    pub const TAG_UNIT_LIMIT: usize = 2048;
    /// Visible UTF-16 units Grey Hack allows in a line before it splits the line.
    pub const VISIBLE_UNIT_LIMIT: usize = 256;

    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self {
            text,
            split_rule: LineSplitRule::Game,
        }
    }

    #[must_use]
    pub const fn with_split_rule(self, split_rule: LineSplitRule) -> Self {
        Self { split_rule, ..self }
    }

    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let lf_text = self.text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = Vec::new();

        for line in lf_text.split('\n') {
            match self.split_rule {
                LineSplitRule::Game => Self::push_line(line, &mut lines),
                LineSplitRule::Limits(limits) => Self::push_limited_line(line, limits, &mut lines),
            }
        }

        lines
    }

    #[must_use]
    pub fn measure_lines(&self) -> Vec<LineUnitCount> {
        self.text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(|line| {
                let visible = Self::count_visible_units(line);

                LineUnitCount {
                    visible,
                    tags: line.encode_utf16().count() - visible,
                }
            })
            .collect()
    }

    fn push_line(line: &str, lines: &mut Vec<String>) {
        let units: Vec<u16> = line.encode_utf16().collect();
        let length = units.len();

        if length <= Self::VISIBLE_UNIT_LIMIT {
            lines.push(line.to_owned());

            return;
        }

        let visible_length = Self::count_visible_units(line);
        let tag_heavy = length - visible_length > Self::TAG_UNIT_LIMIT;

        if visible_length <= Self::VISIBLE_UNIT_LIMIT && !tag_heavy {
            lines.push(line.to_owned());

            return;
        }

        let chunk = if !tag_heavy && visible_length < length / 2 {
            Self::TAG_HEAVY_CHUNK
        } else {
            Self::CHUNK
        };

        lines.extend(units.chunks(chunk).map(String::from_utf16_lossy));
    }

    fn push_limited_line(line: &str, limits: LineLimits, lines: &mut Vec<String>) {
        let units: Vec<u16> = line.encode_utf16().collect();
        let visible_length = Self::count_visible_units(line);
        let tag_length = units.len() - visible_length;
        let exceeds_text = visible_length > limits.text_per_line;
        let exceeds_tags = limits.tags_per_line.is_some_and(|limit| tag_length > limit);

        if !exceeds_text && !exceeds_tags {
            lines.push(line.to_owned());

            return;
        }

        lines.extend(
            units
                .chunks(limits.text_per_line.max(1))
                .map(String::from_utf16_lossy),
        );
    }

    fn count_visible_units(line: &str) -> usize {
        let mut length = 0;
        let mut remainder = line;

        while let Some(open) = remainder.find('<') {
            length += remainder[..open].encode_utf16().count();

            match remainder[open + 1..].find('>') {
                Some(close) => remainder = &remainder[open + 1 + close + 1..],
                None => {
                    length += remainder[open..].encode_utf16().count();

                    return length;
                }
            }
        }

        length + remainder.encode_utf16().count()
    }
}
