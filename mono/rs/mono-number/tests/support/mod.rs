#![allow(dead_code)]

use serde::Deserialize;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

pub fn load<T: for<'de> Deserialize<'de>>(name: &str) -> T {
    let text = std::fs::read_to_string(format!("{FIXTURES}/{name}")).expect("a fixture file");

    serde_json::from_str(&text).expect("a valid fixture")
}

pub fn to_double(bits: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(bits, 16).expect("hex bits"))
}

pub fn to_float(bits: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(bits, 16).expect("hex bits"))
}

pub fn is_same(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

pub fn is_same_or_both_none(actual_value: Option<f64>, expected_value: Option<f64>) -> bool {
    match (actual_value, expected_value) {
        (Some(left), Some(right)) => is_same(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub fn check(differences: &[String]) {
    assert!(
        differences.is_empty(),
        "{} differences from the game:\n{}",
        differences.len(),
        differences
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[derive(Deserialize)]
pub struct FormatFixtures {
    pub double_formats: Vec<String>,
    pub doubles: Vec<Vec<Option<String>>>,
    pub float_formats: Vec<String>,
    pub floats: Vec<Vec<Option<String>>>,
}

#[derive(Deserialize)]
pub struct ParseFixtures {
    pub styles: Vec<u32>,
    pub texts: Vec<Vec<serde_json::Value>>,
}

#[derive(Deserialize)]
pub struct MathFixtures {
    pub digits: Vec<i32>,
    pub values: Vec<Vec<serde_json::Value>>,
}

pub struct FormatCase<'f> {
    pub bits: &'f str,
    pub format_index: usize,
    pub text: &'f str,
    pub expected_text: &'f Option<String>,
}

pub fn build_format_cases<'f>(
    formats: &'f [String],
    rows: &'f [Vec<Option<String>>],
) -> Vec<FormatCase<'f>> {
    rows.iter()
        .flat_map(|row| {
            let bits = row[0].as_deref().expect("bits");

            formats.iter().enumerate().zip(&row[1..]).map(
                move |((format_index, text), expected_text)| FormatCase {
                    bits,
                    format_index,
                    text,
                    expected_text,
                },
            )
        })
        .collect()
}

pub struct ParseCase<'f> {
    pub text: &'f str,
    pub styles: mono_number::NumberStyles,
    pub number: Option<String>,
    pub integer: Option<i32>,
}

pub fn build_parse_cases(fixtures: &ParseFixtures) -> Vec<ParseCase<'_>> {
    fixtures
        .texts
        .iter()
        .flat_map(|row| {
            let text = row[0].as_str().expect("a text");

            fixtures
                .styles
                .iter()
                .zip(&row[1..])
                .map(move |(&style, result)| {
                    let styles = mono_number::NumberStyles::from_bits(style).expect("known styles");
                    let (number, integer): (Option<String>, Option<i32>) =
                        serde_json::from_value(result.clone()).expect("a result pair");

                    ParseCase {
                        text,
                        styles,
                        number,
                        integer,
                    }
                })
        })
        .collect()
}
