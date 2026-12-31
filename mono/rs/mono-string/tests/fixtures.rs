use std::cmp::Ordering;

use mono_string::{compare_ordinal, hash_code, to_lower, to_upper, utf16};
use support::{as_text, check, load_string_fixtures, read_rows, to_number, to_position};

use crate::support;

#[test]
fn should_measure_lengths_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "texts");
    let lengths: Vec<i64> = rows
        .iter()
        .map(|row| i64::try_from(utf16::len(as_text(&row[0]))).expect("small"))
        .collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&lengths)
        .filter(|(row, length)| **length != to_number(&row[1]))
        .map(|(row, length)| {
            format!(
                "{:?}.Length: game {}, ours {length}",
                as_text(&row[0]),
                row[1]
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_hash_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "texts");
    let hashes: Vec<i64> = rows
        .iter()
        .map(|row| i64::from(hash_code(as_text(&row[0]))))
        .collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&hashes)
        .filter(|(row, hash)| **hash != to_number(&row[2]))
        .map(|(row, hash)| {
            format!(
                "{:?}.GetHashCode(): game {}, ours {hash}",
                as_text(&row[0]),
                row[2]
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_upper_case_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "texts");
    let upper_texts: Vec<_> = rows.iter().map(|row| to_upper(as_text(&row[0]))).collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&upper_texts)
        .filter(|(row, upper_text)| **upper_text != as_text(&row[3]))
        .map(|(row, upper_text)| {
            format!(
                "{:?}.ToUpper(): game {:?}, ours {upper_text:?}",
                as_text(&row[0]),
                row[3]
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_lower_case_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "texts");
    let lower_texts: Vec<_> = rows.iter().map(|row| to_lower(as_text(&row[0]))).collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&lower_texts)
        .filter(|(row, lower_text)| **lower_text != as_text(&row[4]))
        .map(|(row, lower_text)| {
            format!(
                "{:?}.ToLower(): game {:?}, ours {lower_text:?}",
                as_text(&row[0]),
                row[4]
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_compare_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "compare");
    let outcomes: Vec<Ordering> = rows
        .iter()
        .map(|row| compare_ordinal(as_text(&row[0]), as_text(&row[1])))
        .collect();
    let mut differences = Vec::new();

    for (row, &actual_ordering) in rows.iter().zip(&outcomes) {
        let (left, right) = (as_text(&row[0]), as_text(&row[1]));
        let expected_ordering = to_number(&row[2]).cmp(&0);

        if actual_ordering != expected_ordering {
            differences.push(format!(
                "Compare({left:?}, {right:?}): game {expected_ordering:?}, ours {actual_ordering:?}"
            ));
        }

        if actual_ordering != Ordering::Equal && left.cmp(right) != actual_ordering {
            assert!(
                left.chars()
                    .chain(right.chars())
                    .any(|character| character >= '\u{E000}')
            );
        }
    }

    check(&differences);
}

#[test]
fn should_slice_like_the_game() {
    let fixtures = load_string_fixtures();
    let cases: Vec<(&str, usize, usize, String)> = read_rows(&fixtures, "substring")
        .iter()
        .map(|row| {
            let start = usize::try_from(to_number(&row[1])).expect("a position");
            let length = usize::try_from(to_number(&row[2])).expect("a length");
            let units: Vec<u16> = row[3]
                .as_array()
                .expect("units")
                .iter()
                .map(|unit| u16::try_from(to_number(unit)).expect("a unit"))
                .collect();

            (
                as_text(&row[0]),
                start,
                length,
                String::from_utf16_lossy(&units),
            )
        })
        .collect();
    let outcomes: Vec<_> = cases
        .iter()
        .map(|(value, start, length, _)| utf16::substring(value, *start..*start + *length))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|((_, _, _, expected_text), actual_text)| actual_text.as_ref() != expected_text.as_str())
        .map(|((value, start, length, expected_text), actual_text)| {
            format!("{value:?}.Substring({start}, {length}): game {expected_text:?}, ours {actual_text:?}")
        })
        .collect();

    check(&differences);
}

#[test]
fn should_find_the_first_index_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "search");
    let first_indexes: Vec<i64> = rows
        .iter()
        .map(|row| to_position(utf16::index_of(as_text(&row[0]), as_text(&row[1]))))
        .collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&first_indexes)
        .filter(|(row, first_index)| **first_index != to_number(&row[2]))
        .map(|(row, first_index)| {
            format!(
                "{:?}.IndexOf({:?}): game {}, ours {first_index}",
                as_text(&row[0]),
                as_text(&row[1]),
                row[2]
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_find_the_last_index_like_the_game() {
    let fixtures = load_string_fixtures();
    let rows = read_rows(&fixtures, "search");
    let last_indexes: Vec<i64> = rows
        .iter()
        .map(|row| to_position(utf16::last_index_of(as_text(&row[0]), as_text(&row[1]))))
        .collect();
    let differences: Vec<String> = rows
        .iter()
        .zip(&last_indexes)
        .filter(|(row, last_index)| **last_index != to_number(&row[3]))
        .map(|(row, last_index)| {
            format!(
                "{:?}.LastIndexOf({:?}): game {}, ours {last_index}",
                as_text(&row[0]),
                as_text(&row[1]),
                row[3]
            )
        })
        .collect();

    check(&differences);
}
