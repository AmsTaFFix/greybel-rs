use std::fmt::Write as _;

use fancy_regex::Captures;

use super::capture::CaptureSet;
use super::cursor::{Cursor, is_word_character};
use super::error::{PatternError, Reason};
use super::groups::GroupTable;

pub struct Replacement {
    pieces: Vec<Piece>,
}

enum Piece {
    Template(String),
    PreMatch,
    PostMatch,
}

enum Substitution {
    Dollar,
    Group(usize),
    PreMatch,
    PostMatch,
    Input,
}

impl Replacement {
    pub fn new(replacement: &str, groups: &GroupTable, input: &str) -> Result<Self, PatternError> {
        let mut cursor = Cursor::new(replacement);
        let mut pieces = Vec::new();
        let mut template = String::new();

        loop {
            push_text(
                &mut template,
                cursor.take_while(|character| character != '$'),
            );
            if !cursor.consume('$') {
                break;
            }

            let substitution = parse_substitution(&mut cursor, groups)
                .map_err(|reason| PatternError::new(replacement, reason))?;
            let piece = match substitution {
                None | Some(Substitution::Dollar) => {
                    template.push_str("$$");
                    continue;
                }
                Some(Substitution::Group(index)) => {
                    let _ = write!(template, "${{{index}}}");

                    continue;
                }
                Some(Substitution::Input) => {
                    push_text(&mut template, input);
                    continue;
                }
                Some(Substitution::PreMatch) => Piece::PreMatch,
                Some(Substitution::PostMatch) => Piece::PostMatch,
            };

            if !template.is_empty() {
                pieces.push(Piece::Template(std::mem::take(&mut template)));
            }

            pieces.push(piece);
        }

        if !template.is_empty() {
            pieces.push(Piece::Template(template));
        }

        Ok(Self { pieces })
    }

    #[must_use]
    pub fn template(&self) -> Option<&str> {
        match self.pieces.as_slice() {
            [] => Some(""),
            [Piece::Template(template)] => Some(template),
            _ => None,
        }
    }

    #[must_use]
    pub fn expand(&self, captures: &Captures<'_>, input: &str) -> String {
        let full_match = captures.get(0).expect("group 0 is the match");
        let mut output = String::new();

        for piece in &self.pieces {
            match piece {
                Piece::Template(template) => captures.expand(template, &mut output),
                Piece::PreMatch => output.push_str(&input[..full_match.start()]),
                Piece::PostMatch => output.push_str(&input[full_match.end()..]),
            }
        }

        output
    }

    pub fn expand_captures(&self, captures: &CaptureSet, input: &str) -> String {
        let (match_start, match_end) = captures.span(0).expect("group 0 is the match");
        let mut output = String::new();

        for piece in &self.pieces {
            match piece {
                Piece::Template(template) => captures.expand(template, input, &mut output),
                Piece::PreMatch => output.push_str(&input[..match_start]),
                Piece::PostMatch => output.push_str(&input[match_end..]),
            }
        }

        output
    }
}

fn push_text(template: &mut String, text: &str) {
    template.push_str(&text.replace('$', "$$"));
}

fn parse_substitution(
    cursor: &mut Cursor<'_>,
    groups: &GroupTable,
) -> Result<Option<Substitution>, Reason> {
    let start_position = cursor.position();
    let has_braces = cursor.peek() == Some('{') && cursor.peek_nth(1).is_some();

    if has_braces {
        cursor.advance();
    }

    let substitution = match cursor.peek() {
        Some(character) if character.is_ascii_digit() => {
            let number = cursor.parse_decimal()?;

            (!has_braces || cursor.consume('}'))
                .then(|| groups.find_index(number))
                .flatten()
                .map(Substitution::Group)
        }
        Some(character) if has_braces && is_word_character(character) => {
            let name = cursor.take_name();

            cursor
                .consume('}')
                .then(|| {
                    groups
                        .find_number(name)
                        .and_then(|number| groups.find_index(number))
                })
                .flatten()
                .map(Substitution::Group)
        }
        Some(character) if !has_braces => {
            let substitution = match character {
                '$' => Some(Substitution::Dollar),
                '&' => Some(Substitution::Group(0)),
                '`' => Some(Substitution::PreMatch),
                '\'' => Some(Substitution::PostMatch),
                '+' => groups
                    .find_index(groups.last_number())
                    .map(Substitution::Group),
                '_' => Some(Substitution::Input),
                _ => None,
            };

            if substitution.is_some() {
                cursor.advance();
            }

            substitution
        }
        _ => None,
    };

    if substitution.is_none() {
        cursor.reset(start_position);
    }

    Ok(substitution)
}

#[cfg(test)]
#[path = "tests/replacement.rs"]
mod tests;
