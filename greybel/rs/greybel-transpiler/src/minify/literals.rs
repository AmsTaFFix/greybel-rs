use std::borrow::Cow;

use greybel_core::LiteralValue;
use greybel_core::syntax::Literal;
use greybel_symbols::literals::NULL;
use rustc_hash::{FxBuildHasher, FxHashMap};

use crate::emit::{LineBreakStyle, LiteralStyle, LiteralText};
use crate::names::NameTable;

const MIN_LENGTH: usize = 2;
const MIN_OCCURRENCES: usize = 2;
const MIN_TOTAL_LENGTH: usize = 10;

#[derive(Debug, Clone)]
struct Entry {
    occurrences: usize,
    total_length: usize,
    hoisted_literal: Option<HoistedLiteral>,
}

#[derive(Debug, Clone)]
struct HoistedLiteral {
    variable: Box<str>,
    literal: Literal,
    source: Box<str>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct LiteralTable {
    entries: Vec<Entry>,
    entry_indexes: FxHashMap<Box<str>, usize>,
}

impl LiteralTable {
    pub(super) fn with_capacity(count: usize) -> Self {
        Self {
            entries: Vec::with_capacity(count),
            entry_indexes: FxHashMap::with_capacity_and_hasher(count, FxBuildHasher),
        }
    }

    pub(super) fn add(&mut self, literal: &Literal, source: &str, variables: &mut NameTable) {
        let key = Self::compute_key(literal, source);
        let length = if key.is_ascii() {
            key.len()
        } else {
            key.encode_utf16().count()
        };

        if length < MIN_LENGTH {
            return;
        }

        let Some(&index) = self.entry_indexes.get(key.as_ref()) else {
            self.entry_indexes
                .insert(key.as_ref().into(), self.entries.len());
            self.entries.push(Entry {
                occurrences: 1,
                total_length: length,
                hoisted_literal: None,
            });

            return;
        };
        let entry = &mut self.entries[index];

        entry.occurrences += 1;
        entry.total_length += length;
        if entry.hoisted_literal.is_none()
            && entry.occurrences > MIN_OCCURRENCES
            && entry.total_length > MIN_TOTAL_LENGTH
            && let Some(variable) = variables.create(&format!("\0{key}"))
        {
            entry.hoisted_literal = Some(HoistedLiteral {
                variable: variable.into(),
                literal: literal.clone(),
                source: source.into(),
            });
        }
    }

    pub(super) fn hoisted_variable(&self, literal: &Literal, source: &str) -> Option<&str> {
        let index = *self
            .entry_indexes
            .get(Self::compute_key(literal, source).as_ref())?;
        let hoisted_literal = self.entries[index].hoisted_literal.as_ref()?;

        Some(&hoisted_literal.variable)
    }

    pub(super) fn hoisted_entries<'a>(
        &'a self,
        line_breaks: LineBreakStyle<'a>,
    ) -> impl Iterator<Item = (&'a str, String)> {
        let rendered_entries = self.entries.iter().filter_map(move |entry| {
            let hoisted_literal = entry.hoisted_literal.as_ref()?;
            let text = LiteralText::new(
                &hoisted_literal.literal,
                &hoisted_literal.source,
                LiteralStyle::Source,
            )
            .with_line_breaks(line_breaks);

            Some((
                text.rewrites(),
                (&*hoisted_literal.variable, text.to_string()),
            ))
        });
        let (rewritten_entries, plain_entries): (Vec<_>, Vec<_>) =
            rendered_entries.partition(|(needs_rewrite, _)| *needs_rewrite);

        plain_entries
            .into_iter()
            .chain(rewritten_entries)
            .map(|(_, entry)| entry)
    }

    fn compute_key<'s>(literal: &Literal, source: &'s str) -> Cow<'s, str> {
        match (&literal.value, literal.has_negation) {
            (LiteralValue::Nil, _) => Cow::Borrowed(NULL),
            (LiteralValue::Boolean(value), is_negative) => {
                Cow::Borrowed(match (is_negative, value) {
                    (false, true) => "1",
                    (false, false) => "0",
                    (true, true) => "-1",
                    (true, false) => "-0",
                })
            }
            (LiteralValue::Number(_), true) => Cow::Owned(format!("-{source}")),
            (LiteralValue::Number(_) | LiteralValue::String(_), _) => Cow::Borrowed(source),
        }
    }
}

#[cfg(test)]
#[path = "tests/literals.rs"]
mod tests;
