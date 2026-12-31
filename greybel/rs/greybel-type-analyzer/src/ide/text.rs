#[derive(Clone, Copy)]
pub(crate) struct SourceText<'a> {
    source: &'a str,
}

impl<'a> SourceText<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self { source }
    }

    fn is_name(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }

    pub(crate) fn name_start(self, end: usize) -> usize {
        self.word_start(end, Self::is_name)
    }

    pub(crate) fn word_start(self, end: usize, is_word: impl Fn(char) -> bool) -> usize {
        self.source[..end]
            .char_indices()
            .rev()
            .take_while(|&(_, c)| is_word(c))
            .last()
            .map_or(end, |(start, _)| start)
    }

    pub(crate) fn member_chain_before(self, end: usize) -> Option<Vec<String>> {
        let mut names = Vec::new();
        let mut end = end;

        loop {
            let start = self.name_start(end);

            if start == end {
                return None;
            }

            names.push(self.source[start..end].to_owned());

            let before = self.source[..start].chars().next_back();

            if before != Some('.') {
                let is_name_start =
                    before.is_none_or(|c| !Self::is_name(c) && !matches!(c, ')' | ']' | '"'));

                names.reverse();

                return is_name_start.then_some(names);
            }

            end = start - 1;
        }
    }

    /// Reads the line forward to know which quotes open a string.
    pub(crate) fn open_call(self, offset: usize) -> Option<(usize, usize)> {
        let line_start = self.source[..offset]
            .rfind(['\n', '\r'])
            .map_or(0, |at| at + 1);
        let text = &self.source[line_start..offset];
        let mut brackets: Vec<(char, usize, usize)> = Vec::new();
        let mut in_string = false;

        for (at, c) in text.char_indices() {
            if c == '"' {
                in_string = !in_string;
                continue;
            }

            if in_string {
                continue;
            }

            match c {
                '(' | '[' | '{' => brackets.push((c, at, 0)),
                ')' | ']' | '}' => {
                    brackets.pop();
                }
                ',' => {
                    if let Some((_, _, commas)) = brackets.last_mut() {
                        *commas += 1;
                    }
                }
                _ => {}
            }
        }

        let &(bracket, open_paren, active_parameter) = brackets.last()?;

        if bracket != '(' {
            return None;
        }

        let callee_end = self.source[..line_start + open_paren].trim_end().len();

        Some((callee_end, active_parameter))
    }
}

#[cfg(test)]
#[path = "tests/text.rs"]
mod tests;
