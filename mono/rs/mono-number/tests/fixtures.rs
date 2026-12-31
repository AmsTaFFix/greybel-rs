use mono_number::{Format, NumberStyles, hash_code, parse_f64, parse_i32, round, round_to_even};
use support::{
    FormatFixtures, MathFixtures, ParseFixtures, build_format_cases, build_parse_cases, check,
    is_same, is_same_or_both_none, load, to_double, to_float,
};

use crate::support;

#[test]
fn should_format_doubles_like_the_game() {
    let fixtures: FormatFixtures = load("format.json");
    let formats: Vec<Format> = fixtures
        .double_formats
        .iter()
        .map(|format| Format::new(format))
        .collect();
    let cases = build_format_cases(&fixtures.double_formats, &fixtures.doubles);
    let outcomes: Vec<Option<String>> = cases
        .iter()
        .map(|case| {
            formats[case.format_index]
                .format_f64(to_double(case.bits))
                .ok()
        })
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|(case, actual_text)| *actual_text != case.expected_text)
        .map(|(case, actual_text)| {
            let (bits, text, expected_text, value) = (
                case.bits,
                case.text,
                case.expected_text,
                to_double(case.bits),
            );

            format!(
                "double {value:e} ({bits}) {text:?}: game {expected_text:?}, ours {actual_text:?}"
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_format_floats_like_the_game() {
    let fixtures: FormatFixtures = load("format.json");
    let formats: Vec<Format> = fixtures
        .float_formats
        .iter()
        .map(|format| Format::new(format))
        .collect();
    let cases = build_format_cases(&fixtures.float_formats, &fixtures.floats);
    let outcomes: Vec<Option<String>> = cases
        .iter()
        .map(|case| {
            formats[case.format_index]
                .format_f32(to_float(case.bits))
                .ok()
        })
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|(case, actual_text)| *actual_text != case.expected_text)
        .map(|(case, actual_text)| {
            let (bits, text, expected_text, value) = (
                case.bits,
                case.text,
                case.expected_text,
                to_float(case.bits),
            );

            format!(
                "float {value:e} ({bits}) {text:?}: game {expected_text:?}, ours {actual_text:?}"
            )
        })
        .collect();

    check(&differences);
}

#[test]
fn should_parse_doubles_like_the_game() {
    let fixtures: ParseFixtures = load("parse.json");
    let cases: Vec<_> = build_parse_cases(&fixtures)
        .into_iter()
        .filter(|case| !case.styles.contains(NumberStyles::ALLOW_HEX_SPECIFIER))
        .collect();
    let outcomes: Vec<Option<f64>> = cases
        .iter()
        .map(|case| parse_f64(case.text, case.styles))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter_map(|(case, &actual_value)| {
            let (text, styles) = (case.text, case.styles);
            let expected_value = case.number.as_deref().map(to_double);

            (!is_same_or_both_none(actual_value, expected_value)).then(|| {
                format!("double.TryParse({text:?}, {styles:?}): game {expected_value:?}, ours {actual_value:?}")
            })
        })
        .collect();

    check(&differences);
}

#[test]
fn should_parse_integers_like_the_game() {
    let fixtures: ParseFixtures = load("parse.json");
    let cases = build_parse_cases(&fixtures);
    let outcomes: Vec<Option<i32>> = cases
        .iter()
        .map(|case| parse_i32(case.text, case.styles))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|(case, actual_value)| **actual_value != case.integer)
        .map(|(case, actual_value)| {
            let (text, styles, integer) = (case.text, case.styles, case.integer);

            format!("int.TryParse({text:?}, {styles:?}): game {integer:?}, ours {actual_value:?}")
        })
        .collect();

    check(&differences);
}

#[test]
fn should_round_to_even_like_the_game() {
    let fixtures: MathFixtures = load("math.json");
    let cases: Vec<(f64, f64)> = fixtures
        .values
        .iter()
        .map(|row| {
            (
                to_double(row[0].as_str().expect("bits")),
                to_double(row[1].as_str().expect("bits")),
            )
        })
        .collect();
    let outcomes: Vec<f64> = cases
        .iter()
        .map(|&(value, _)| round_to_even(value))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|((_, expected_value), actual_value)| !is_same(**actual_value, *expected_value))
        .map(|((value, expected_value), actual_value)| {
            format!("Math.Round({value:e}): game {expected_value:e}, ours {actual_value:e}")
        })
        .collect();

    check(&differences);
}

#[test]
fn should_hash_doubles_like_the_game() {
    let fixtures: MathFixtures = load("math.json");
    let cases: Vec<(f64, i64)> = fixtures
        .values
        .iter()
        .map(|row| {
            (
                to_double(row[0].as_str().expect("bits")),
                row[2].as_i64().expect("a hash"),
            )
        })
        .collect();
    let outcomes: Vec<i64> = cases
        .iter()
        .map(|&(value, _)| i64::from(hash_code(value)))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|((_, expected_value), actual_value)| *actual_value != expected_value)
        .map(|((value, expected_value), actual_value)| {
            format!("{value:e}.GetHashCode(): game {expected_value}, ours {actual_value}")
        })
        .collect();

    check(&differences);
}

#[test]
fn should_round_to_digits_like_the_game() {
    let fixtures: MathFixtures = load("math.json");
    let cases: Vec<(f64, i32, Option<f64>)> = fixtures
        .values
        .iter()
        .flat_map(|row| {
            let value = to_double(row[0].as_str().expect("bits"));

            fixtures
                .digits
                .iter()
                .zip(&row[3..])
                .map(move |(&digits, expected_value)| {
                    (value, digits, expected_value.as_str().map(to_double))
                })
        })
        .collect();
    let outcomes: Vec<Option<f64>> = cases
        .iter()
        .map(|&(value, digits, _)| round(value, digits))
        .collect();
    let differences: Vec<String> = cases
        .iter()
        .zip(&outcomes)
        .filter(|((_, _, expected_value), actual_value)| {
            !is_same_or_both_none(**actual_value, *expected_value)
        })
        .map(|((value, digits, expected_value), actual_value)| {
            format!(
                "Math.Round({value:e}, {digits}): game {expected_value:?}, ours {actual_value:?}"
            )
        })
        .collect();

    check(&differences);
}
