//! Uses Mono's older Unicode case tables.

mod tables;

use std::borrow::Cow;

use tables::{LOWERCASE_MAPPINGS, UPPERCASE_MAPPINGS};

#[must_use]
pub fn to_upper(text: &str) -> Cow<'_, str> {
    map_case(text, &UPPERCASE_MAPPINGS, |character| {
        character.to_ascii_uppercase()
    })
}

#[must_use]
pub fn to_lower(text: &str) -> Cow<'_, str> {
    map_case(text, &LOWERCASE_MAPPINGS, |character| {
        character.to_ascii_lowercase()
    })
}

fn map_case<'t>(text: &'t str, table: &[(u16, u16)], map_ascii: fn(char) -> char) -> Cow<'t, str> {
    let map_unit = |character: char| -> char {
        if character.is_ascii() {
            return map_ascii(character);
        }

        let Ok(code) = u16::try_from(u32::from(character)) else {
            return character;
        };

        table
            .binary_search_by_key(&code, |&(source_unit, _)| source_unit)
            .ok()
            .and_then(|index| char::from_u32(u32::from(table[index].1)))
            .unwrap_or(character)
    };

    match text
        .char_indices()
        .find(|&(_, character)| map_unit(character) != character)
    {
        None => Cow::Borrowed(text),
        Some((change_start, _)) => {
            let mut output = String::with_capacity(text.len());

            output.push_str(&text[..change_start]);
            output.extend(text[change_start..].chars().map(map_unit));

            Cow::Owned(output)
        }
    }
}
