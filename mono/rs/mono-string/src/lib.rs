mod case;
pub mod collation;
pub mod utf16;

use std::cmp::Ordering;

pub use case::{to_lower, to_upper};

#[must_use]
pub fn compare_ordinal(a: &str, b: &str) -> Ordering {
    let Some(mismatch) = a.bytes().zip(b.bytes()).position(|(x, y)| x != y) else {
        return a.len().cmp(&b.len());
    };
    let mut start = mismatch;

    while !a.is_char_boundary(start) {
        start -= 1;
    }

    let encode_units = |text: &str| {
        let mut units = [0u16; 2];
        let character = text[start..].chars().next().expect("a character");
        let unit_count = character.encode_utf16(&mut units).len();

        (units, unit_count)
    };
    let (left_units, left_count) = encode_units(a);
    let (right_units, right_count) = encode_units(b);

    left_units[..left_count].cmp(&right_units[..right_count])
}

#[must_use]
pub fn hash_code(text: &str) -> i32 {
    const MULTIPLIER: i32 = 1_566_083_941;
    let update_hash = |hash: i32, unit: u16| ((hash << 5).wrapping_add(hash)) ^ i32::from(unit);
    let mut units = text.encode_utf16().take_while(|&unit| unit != 0);
    let (mut first_hash, mut second_hash) = (5381_i32, 5381_i32);

    while let Some(unit) = units.next() {
        first_hash = update_hash(first_hash, unit);

        let Some(unit) = units.next() else { break };

        second_hash = update_hash(second_hash, unit);
    }

    first_hash.wrapping_add(second_hash.wrapping_mul(MULTIPLIER))
}
