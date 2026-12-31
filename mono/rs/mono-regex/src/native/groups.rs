use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashMap;

use super::ast::Node;
use super::class;
use super::cursor::{Cursor, is_word_character};
use super::error::Reason;
use super::options::Options;

#[derive(Debug, Default)]
pub struct SlotTable {
    numbers: BTreeSet<u32>,
    names: FxHashMap<String, u32>,
}

impl SlotTable {
    pub fn count(pattern: &str, mut options: Options) -> Result<Self, Reason> {
        let mut cursor = Cursor::new(pattern);
        let mut slots = Self::default();
        let mut names = Vec::new();
        let mut group_stack = Vec::new();
        let mut next_capture_number = 1;
        let mut expects_condition = false;

        loop {
            let start_position = cursor.position();
            let Some(character) = cursor.advance() else {
                break;
            };

            match character {
                '\\' if cursor.peek().is_some() => skip_escape(&mut cursor)?,
                '#' if options.ignores_whitespace => {
                    cursor.reset(start_position);
                    cursor.skip_trivia(true)?;
                }
                '[' => class::skip(&mut cursor)?,
                ')' => {
                    if let Some(outer_options) = group_stack.pop() {
                        options = outer_options;
                    }
                }
                '(' if cursor.remainder().starts_with("?#") => {
                    cursor.reset(start_position);
                    cursor.skip_trivia(options.ignores_whitespace)?;
                }
                '(' => {
                    group_stack.push(options);

                    let condition = std::mem::take(&mut expects_condition);

                    if !cursor.consume('?') {
                        if !(options.is_explicit_capture || condition) {
                            slots.numbers.insert(next_capture_number);
                            next_capture_number += 1;
                        }
                    } else if matches!(cursor.peek(), Some('<' | '\''))
                        && cursor.peek_nth(1).is_some()
                    {
                        cursor.advance();

                        match cursor.peek() {
                            Some('1'..='9') => {
                                slots.numbers.insert(cursor.parse_decimal()?);
                            }
                            Some(character) if character != '0' && is_word_character(character) => {
                                names.push(cursor.take_name())
                            }
                            _ => {}
                        }
                    } else {
                        options.scan(&mut cursor);

                        match cursor.peek() {
                            Some(')') => {
                                cursor.advance();
                                group_stack.pop();
                            }
                            Some('(') => expects_condition = true,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        let mut next_number = next_capture_number;

        for name in names {
            if slots.names.contains_key(name) {
                continue;
            }

            while slots.numbers.contains(&next_number) {
                next_number += 1;
            }

            slots.numbers.insert(next_number);
            slots.names.insert(name.to_owned(), next_number);
            next_number += 1;
        }

        Ok(slots)
    }

    pub fn contains(&self, number: u32) -> bool {
        number == 0 || self.numbers.contains(&number)
    }

    pub fn find_number(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }
}

fn skip_escape(cursor: &mut Cursor<'_>) -> Result<(), Reason> {
    if cursor
        .peek()
        .is_some_and(|character| "bBAGZzwWsSdDpP".contains(character))
    {
        cursor.advance();

        return Ok(());
    }

    let start_position = cursor.position();

    if cursor.parse_backreference()?.is_none() {
        cursor.reset(start_position);
        cursor.parse_character_escape()?;
    }

    Ok(())
}

#[derive(Debug, Default)]
pub struct GroupTable {
    indices: BTreeMap<u32, usize>,
    names: FxHashMap<String, u32>,
}

impl GroupTable {
    pub fn new(node: &Node, slots: SlotTable) -> Result<Self, Reason> {
        let mut indices = BTreeMap::new();

        for (index, number) in (1..).zip(node.captures()) {
            if indices.insert(number, index).is_some() {
                let name = slots
                    .names
                    .iter()
                    .find(|&(_, &slot_number)| slot_number == number)
                    .map_or_else(|| number.to_string(), |(name, _)| name.clone());

                return Err(Reason::DuplicateGroup(name));
            }
        }

        Ok(Self {
            indices,
            names: slots.names,
        })
    }

    pub fn find_index(&self, number: u32) -> Option<usize> {
        match number {
            0 => Some(0),
            number => self.indices.get(&number).copied(),
        }
    }

    pub fn find_number(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }

    pub fn last_number(&self) -> u32 {
        self.indices.keys().next_back().copied().unwrap_or(0)
    }

    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.indices.values().copied()
    }
}
