use std::sync::LazyLock;

use fancy_regex::Regex;

use super::error::Reason;

pub const WORD_CHARACTER_CLASSES: &str = r"\p{L}\p{Mn}\p{Nd}\p{Pc}";

const MAX_NUMBER: u32 = i32::MAX.unsigned_abs();

pub fn is_word_character(character: char) -> bool {
    static WORD_CHARACTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"\A[{WORD_CHARACTER_CLASSES}\x{{200C}}\x{{200D}}]\z"
        ))
        .expect("valid pattern")
    });

    if character.is_ascii() {
        return character.is_ascii_alphanumeric() || character == '_';
    }

    WORD_CHARACTER
        .is_match(character.encode_utf8(&mut [0; 4]))
        .unwrap_or(false)
}

fn is_pattern_whitespace(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\x0c' | '\r' | ' ')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference<'t> {
    Number(u32),
    Name(&'t str),
    BareNumber(u32),
}

#[derive(Debug, Clone)]
pub struct Cursor<'t> {
    text: &'t str,
    position: usize,
}

impl<'t> Cursor<'t> {
    pub fn new(text: &'t str) -> Self {
        Self { text, position: 0 }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn reset(&mut self, position: usize) {
        self.position = position;
    }

    pub fn remainder(&self) -> &'t str {
        &self.text[self.position..]
    }

    pub fn peek(&self) -> Option<char> {
        self.remainder().chars().next()
    }

    pub fn peek_nth(&self, offset: usize) -> Option<char> {
        self.remainder().chars().nth(offset)
    }

    pub fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;

        self.position += character.len_utf8();

        Some(character)
    }

    pub fn consume(&mut self, expected_character: char) -> bool {
        let is_present = self.peek() == Some(expected_character);

        if is_present {
            self.position += expected_character.len_utf8();
        }

        is_present
    }

    pub fn take_while(&mut self, mut predicate: impl FnMut(char) -> bool) -> &'t str {
        let remainder = self.remainder();
        let length = remainder
            .find(|character| !predicate(character))
            .unwrap_or(remainder.len());

        self.position += length;

        &remainder[..length]
    }

    pub fn skip_trivia(&mut self, ignores_whitespace: bool) -> Result<(), Reason> {
        loop {
            if ignores_whitespace {
                self.take_while(is_pattern_whitespace);
                if self.peek() == Some('#') {
                    self.take_while(|character| character != '\n');
                    continue;
                }
            }

            if !self.remainder().starts_with("(?#") {
                return Ok(());
            }

            self.take_while(|character| character != ')');
            if !self.consume(')') {
                return Err(Reason::UnterminatedComment);
            }
        }
    }

    pub fn starts_with_quantifier(&self) -> bool {
        let remainder = self.remainder().as_bytes();
        let count_digits = |offset: usize| {
            remainder[offset..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count()
        };

        match remainder.first() {
            Some(b'*' | b'+' | b'?') => true,
            Some(b'{') => {
                let min_end = 1 + count_digits(1);

                min_end > 1
                    && match remainder.get(min_end) {
                        Some(b'}') => true,
                        Some(b',') => {
                            let max_end = min_end + 1 + count_digits(min_end + 1);

                            remainder.get(max_end) == Some(&b'}')
                        }
                        _ => false,
                    }
            }
            _ => false,
        }
    }

    pub fn parse_decimal(&mut self) -> Result<u32, Reason> {
        self.take_while(|character| character.is_ascii_digit())
            .bytes()
            .try_fold(0_u32, |number, digit| {
                number
                    .checked_mul(10)?
                    .checked_add(u32::from(digit - b'0'))
                    .filter(|&number| number <= MAX_NUMBER)
            })
            .ok_or(Reason::CaptureGroupOutOfRange)
    }

    pub fn take_name(&mut self) -> &'t str {
        self.take_while(is_word_character)
    }

    pub fn parse_property_name(&mut self) -> Result<&'t str, Reason> {
        if self.peek_nth(2).is_none() {
            return Err(Reason::IncompleteSlashP);
        }

        if !self.consume('{') {
            return Err(Reason::MalformedSlashP);
        }

        let name = self.take_while(|character| is_word_character(character) || character == '-');

        if !self.consume('}') {
            return Err(Reason::IncompleteSlashP);
        }

        Ok(name)
    }

    pub fn parse_backreference(&mut self) -> Result<Option<Reference<'t>>, Reason> {
        let closing_delimiter = if self.consume('k') {
            let closing_delimiter = match self.advance() {
                Some('<') => '>',
                Some('\'') => '\'',
                _ => return Err(Reason::MalformedNameRef),
            };

            if self.peek().is_none() {
                return Err(Reason::MalformedNameRef);
            }

            Some(closing_delimiter)
        } else if matches!(self.peek(), Some('<' | '\'')) && self.peek_nth(1).is_some() {
            Some(if self.advance() == Some('<') {
                '>'
            } else {
                '\''
            })
        } else {
            None
        };

        Ok(match (closing_delimiter, self.peek()) {
            (Some(closing_delimiter), Some(character)) if character.is_ascii_digit() => {
                let number = self.parse_decimal()?;

                self.consume(closing_delimiter)
                    .then_some(Reference::Number(number))
            }
            (None, Some('1'..='9')) => Some(Reference::BareNumber(self.parse_decimal()?)),
            (Some(closing_delimiter), Some(character)) if is_word_character(character) => {
                let name = self.take_name();

                self.consume(closing_delimiter)
                    .then_some(Reference::Name(name))
            }
            _ => None,
        })
    }

    pub fn parse_character_escape(&mut self) -> Result<char, Reason> {
        let character = self.advance().ok_or(Reason::IllegalEndEscape)?;

        Ok(match character {
            '0'..='7' => self.parse_octal(character),
            'x' => self.parse_hex(2)?,
            'u' => self.parse_hex(4)?,
            'a' => '\x07',
            'b' => '\x08',
            'e' => '\x1b',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            'c' => self.parse_control()?,
            character if is_word_character(character) => {
                return Err(Reason::UnrecognizedEscape(character));
            }
            character => character,
        })
    }

    fn parse_octal(&mut self, first_digit: char) -> char {
        let mut value = first_digit.to_digit(8).unwrap_or(0);

        for _ in 0..2 {
            let Some(digit) = self.peek().and_then(|character| character.to_digit(8)) else {
                break;
            };

            self.advance();
            value = value * 8 + digit;
        }

        char::from_u32(value & 0xFF).unwrap_or_default()
    }

    fn parse_hex(&mut self, digit_count: usize) -> Result<char, Reason> {
        let code_unit = self.parse_hex_unit(digit_count).ok_or(Reason::TooFewHex)?;

        if let Some(character) = char::from_u32(code_unit) {
            return Ok(character);
        }

        if (0xD800..0xDC00).contains(&code_unit) && self.remainder().starts_with("\\u") {
            self.position += 2;
            if let Some(low_surrogate) = self
                .parse_hex_unit(4)
                .filter(|low_surrogate| (0xDC00..0xE000).contains(low_surrogate))
            {
                let code_point = 0x10000 + ((code_unit - 0xD800) << 10) + (low_surrogate - 0xDC00);

                return char::from_u32(code_point).ok_or(Reason::LoneSurrogate);
            }
        }

        Err(Reason::LoneSurrogate)
    }

    fn parse_hex_unit(&mut self, digit_count: usize) -> Option<u32> {
        let hex_digits = self.remainder().get(..digit_count)?;

        if !hex_digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }

        self.position += digit_count;

        u32::from_str_radix(hex_digits, 16).ok()
    }

    fn parse_control(&mut self) -> Result<char, Reason> {
        let character = self.advance().ok_or(Reason::MissingControl)?;

        u32::from(character.to_ascii_uppercase())
            .checked_sub(u32::from('@'))
            .filter(|&code| code < 0x20)
            .and_then(char::from_u32)
            .ok_or(Reason::UnrecognizedControl)
    }
}
