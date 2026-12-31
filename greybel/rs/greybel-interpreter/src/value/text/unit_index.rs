use std::cell::RefCell;
use std::rc::Rc;

use greybel_core::PositionEncoding;

use super::Text;

#[derive(Debug)]
pub struct UnitIndex {
    len: usize,
    checkpoints: Vec<Checkpoint>,
}

#[derive(Debug, Clone, Copy)]
struct Checkpoint {
    byte: u32,
    unit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitPosition {
    pub byte: usize,
    pub unit: usize,
}

impl UnitIndex {
    const STEP: usize = 16;

    fn new(text: &str, encoding: PositionEncoding) -> Self {
        let mut checkpoints = vec![Checkpoint { byte: 0, unit: 0 }];
        let mut unit = 0;

        for (byte, c) in text.char_indices() {
            let next = unit + encoding.char_len(c);

            while next > checkpoints.len() * Self::STEP {
                checkpoints.push(Checkpoint {
                    byte: Self::to_u32(byte),
                    unit: Self::to_u32(unit),
                });
            }

            unit = next;
        }

        Self {
            len: unit,
            checkpoints,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// The first character boundary at or after `unit`, or the end of the text.
    pub fn seek(&self, text: &str, encoding: PositionEncoding, unit: usize) -> UnitPosition {
        let checkpoint = self.checkpoints[(unit / Self::STEP).min(self.checkpoints.len() - 1)];
        let start = checkpoint.byte as usize;
        let mut position = checkpoint.unit as usize;

        for (offset, c) in text[start..].char_indices() {
            if position >= unit {
                return UnitPosition {
                    byte: start + offset,
                    unit: position,
                };
            }

            position += encoding.char_len(c);
        }

        UnitPosition {
            byte: text.len(),
            unit: position,
        }
    }

    pub fn count_units_before(&self, text: &str, encoding: PositionEncoding, byte: usize) -> usize {
        let index = self
            .checkpoints
            .partition_point(|checkpoint| checkpoint.byte as usize <= byte)
            .saturating_sub(1);
        let checkpoint = self.checkpoints[index];

        checkpoint.unit as usize + encoding.count(&text[checkpoint.byte as usize..byte])
    }

    fn to_u32(value: usize) -> u32 {
        u32::try_from(value).unwrap_or(u32::MAX)
    }
}

/// Entries retain their `Text` allocations so pointer identities cannot be reused while cached.
#[derive(Debug, Default)]
pub struct UnitIndexCache {
    entries: RefCell<Vec<(Text, Rc<UnitIndex>)>>,
}

impl UnitIndexCache {
    const CAPACITY: usize = 16;
    /// Shorter texts are scanned directly; building and caching an index costs more than that scan.
    const MIN_BYTES: usize = 256;

    pub fn is_indexable(text: &Text) -> bool {
        !text.is_ascii() && text.len() >= Self::MIN_BYTES
    }

    pub fn find_index(&self, text: &Text, encoding: PositionEncoding) -> Option<Rc<UnitIndex>> {
        if !Self::is_indexable(text) {
            return None;
        }

        let mut entries = self.entries.borrow_mut();

        if let Some(position) = entries.iter().position(|(entry, _)| entry.ptr_eq(text)) {
            let entry = entries.remove(position);
            let index = Rc::clone(&entry.1);

            entries.insert(0, entry);

            return Some(index);
        }

        let index = Rc::new(UnitIndex::new(text, encoding));

        entries.truncate(Self::CAPACITY - 1);
        entries.insert(0, (text.clone(), Rc::clone(&index)));

        Some(index)
    }
}

#[cfg(test)]
#[path = "tests/unit_index.rs"]
mod tests;
