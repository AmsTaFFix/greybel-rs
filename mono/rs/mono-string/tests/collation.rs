use std::cmp::Ordering;

use mono_string::collation::{compare_units, ends_with_units};
use support::{check_with_total, load_collation_fixtures, parse_units};

use crate::support;

#[test]
fn should_compare_like_the_game() {
    let fixtures = load_collation_fixtures();
    let texts: Vec<Vec<u16>> = fixtures["texts"]
        .as_array()
        .expect("texts")
        .iter()
        .map(parse_units)
        .collect();
    let expected_results = fixtures["compare"].as_str().expect("results").as_bytes();
    let outcomes: Vec<Ordering> = texts
        .iter()
        .flat_map(|left| texts.iter().map(|right| compare_units(left, right)))
        .collect();
    let mut differences = Vec::new();

    for (left_index, left) in texts.iter().enumerate() {
        for (right_index, right) in texts.iter().enumerate() {
            let game_ordering = match expected_results[left_index * texts.len() + right_index] {
                b'-' => Ordering::Less,
                b'0' => Ordering::Equal,
                _ => Ordering::Greater,
            };
            let actual_ordering = outcomes[left_index * texts.len() + right_index];

            if actual_ordering != game_ordering {
                differences.push(format!(
                    "{:?}.CompareTo({:?}): game {game_ordering:?}, ours {actual_ordering:?}",
                    String::from_utf16_lossy(left),
                    String::from_utf16_lossy(right)
                ));
            }
        }
    }

    check_with_total(&differences, expected_results.len());
}

#[test]
fn should_end_with_like_the_game() {
    let fixtures = load_collation_fixtures();
    let cases: Vec<(Vec<u16>, Vec<u16>, bool)> = fixtures["ends_with"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            (
                parse_units(&row[0]),
                parse_units(&row[1]),
                row[2].as_bool().expect("a result"),
            )
        })
        .collect();
    let outcomes: Vec<bool> = cases
        .iter()
        .map(|(text, suffix, _)| ends_with_units(text, suffix))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|((_, _, game_result), actual_result)| *actual_result != game_result)
        .map(|((text, suffix, game_result), actual_result)| {
            format!(
                "{:?}.EndsWith({:?}): game {game_result}, ours {actual_result}",
                String::from_utf16_lossy(text),
                String::from_utf16_lossy(suffix)
            )
        })
        .collect();

    check_with_total(&differences, cases.len());
}
