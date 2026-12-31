#![cfg(feature = "dotnet")]

use std::fmt::Write as _;

use mono_regex::{Match, NativeRegexEngine, RegexEngine, RegexError, RegexOptions};
use support::engine::{
    CASES, NONE, REPLACEMENTS, create_dotnet_engine, describe, format_dotnet_names,
};
use support::native::{DUPLICATE_TAG_PATTERN, create_colour_grid};

use crate::support;

#[test]
fn should_match_ignoring_case() {
    let engine = create_dotnet_engine();
    let match_result = engine.is_match("Hello", "^h", RegexOptions::IGNORE_CASE);

    assert_eq!(match_result, Ok(true));
}

#[test]
fn should_split_around_captures_in_number_order() {
    let engine = create_dotnet_engine();
    let parts = engine.split("a-=b", "(?<x>-)(=)", NONE);

    assert_eq!(
        parts,
        Ok(vec!["a".into(), "=".into(), "-".into(), "b".into()])
    );
}

#[test]
fn should_replace_with_group_references() {
    let engine = create_dotnet_engine();
    let replacement_result = engine.replace("John Smith", r"(\w+) (\w+)", "$2, $1", NONE);

    assert_eq!(replacement_result, Ok("Smith, John".into()));
}

#[test]
fn should_index_matches_in_utf16_units() {
    let engine = create_dotnet_engine();
    let found_matches = engine.matches("aé😀b😀", "😀|b", NONE);
    let indices: Vec<usize> = found_matches
        .expect("matches")
        .iter()
        .map(|regex_match| regex_match.index)
        .collect();

    assert_eq!(indices, [2, 4, 5]);
}

#[test]
fn should_report_a_dotnet_parse_error() {
    let engine = create_dotnet_engine();
    let result = engine.is_match("", "a**", NONE);

    assert_eq!(
        result,
        Err(RegexError::Failure(
            "parsing \"a**\" - Nested quantifier *.".into()
        ))
    );
}

#[test]
fn should_report_a_timeout() {
    let engine = create_dotnet_engine();
    let input = format!("{}b", "a".repeat(40));
    let result = engine.is_match(&input, "(a|aa)+(?=b)c", NONE);

    assert_eq!(result, Err(RegexError::Timeout));
}

#[test]
fn should_replace_back_referenced_lookbehinds_like_the_game() {
    let input = create_colour_grid(78, 128);
    let game_output = create_dotnet_engine().replace(&input, DUPLICATE_TAG_PATTERN, "", NONE);
    let translated_output =
        NativeRegexEngine::default().replace(&input, DUPLICATE_TAG_PATTERN, "", NONE);

    assert!(game_output.is_ok());
    assert_eq!(translated_output, game_output);
}

#[test]
fn should_report_the_translation_differences() {
    let dotnet_engine = create_dotnet_engine();
    let native_engine = NativeRegexEngine::default();
    let mut calls: Vec<(String, String, String)> = Vec::new();

    for &(input, pattern, options) in CASES {
        let format_call = |name: &str| {
            format!(
                "{name}({input:?}, {pattern:?}, {})",
                format_dotnet_names(options)
            )
        };

        calls.push((
            format_call("is_match"),
            describe(&dotnet_engine.is_match(input, pattern, options)),
            describe(&native_engine.is_match(input, pattern, options)),
        ));

        let matches = |engine: &dyn RegexEngine| -> Result<Vec<Match>, RegexError> {
            engine.matches(input, pattern, options)
        };

        calls.push((
            format_call("matches"),
            describe(&matches(&dotnet_engine)),
            describe(&matches(&native_engine)),
        ));
        calls.push((
            format_call("split"),
            describe(&dotnet_engine.split(input, pattern, options)),
            describe(&native_engine.split(input, pattern, options)),
        ));
    }

    for &(input, pattern, replacement) in REPLACEMENTS {
        calls.push((
            format!("replace({input:?}, {pattern:?}, {replacement:?})"),
            describe(&dotnet_engine.replace(input, pattern, replacement, NONE)),
            describe(&native_engine.replace(input, pattern, replacement, NONE)),
        ));
    }

    let mut differences = String::new();

    for (call, game_output, translated_output) in calls
        .iter()
        .filter(|(_, game_output, translated_output)| game_output != translated_output)
    {
        let _ = writeln!(
            differences,
            "{call}\n  game:       {game_output}\n  translated: {translated_output}"
        );
    }

    insta::assert_snapshot!(differences);
}
