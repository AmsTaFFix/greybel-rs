use super::cursor::Cursor;
use crate::RegexOptions;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    pub ignores_case: bool,
    pub is_multiline: bool,
    pub is_singleline: bool,
    pub is_explicit_capture: bool,
    pub ignores_whitespace: bool,
}

impl From<RegexOptions> for Options {
    fn from(options: RegexOptions) -> Self {
        Self {
            ignores_case: options.contains(RegexOptions::IGNORE_CASE),
            is_multiline: options.contains(RegexOptions::MULTILINE),
            is_singleline: options.contains(RegexOptions::SINGLELINE),
            is_explicit_capture: options.contains(RegexOptions::EXPLICIT_CAPTURE),
            ignores_whitespace: options.contains(RegexOptions::IGNORE_PATTERN_WHITESPACE),
        }
    }
}

impl Options {
    pub fn scan(&mut self, cursor: &mut Cursor<'_>) {
        let mut is_enabled = true;

        while let Some(character) = cursor.peek() {
            match character {
                '-' => is_enabled = false,
                '+' => is_enabled = true,
                character if self.set(character, is_enabled) => {}
                _ => return,
            }

            cursor.advance();
        }
    }

    fn set(&mut self, option_letter: char, is_enabled: bool) -> bool {
        let option = match option_letter.to_ascii_lowercase() {
            'i' => &mut self.ignores_case,
            'm' => &mut self.is_multiline,
            's' => &mut self.is_singleline,
            'n' => &mut self.is_explicit_capture,
            'x' => &mut self.ignores_whitespace,
            _ => return false,
        };

        *option = is_enabled;

        true
    }
}
