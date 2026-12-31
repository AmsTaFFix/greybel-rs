use mono_regex::{Match, NativeRegexEngine, RegexEngine, RegexError, RegexOptions};
use support::native::{DUPLICATE_TAG_PATTERN, NONE, create_colour_grid, is_match, split};

use crate::support;

#[test]
fn should_split_on_a_separator() {
    let cases = [("a,b,,c", ","), ("abc", ""), ("abc", "x")];
    let [
        separated_parts,
        empty_pattern_parts,
        missing_separator_parts,
    ] = cases.map(|(input, pattern)| split(input, pattern, NONE));

    assert_eq!(separated_parts, ["a", "b", "", "c"]);
    assert_eq!(empty_pattern_parts, ["", "a", "b", "c", ""]);
    assert_eq!(missing_separator_parts, ["abc"]);
}

#[test]
fn should_keep_captured_groups_when_splitting() {
    let cases = [("a-b", "(-)"), ("a+b", "(-)|(\\+)"), ("a-=b", "(?<x>-)(=)")];
    let [captured_parts, alternation_parts, named_parts] =
        cases.map(|(input, pattern)| split(input, pattern, NONE));

    assert_eq!(captured_parts, ["a", "-", "b"]);
    assert_eq!(alternation_parts, ["a", "+", "b"]);
    assert_eq!(named_parts, ["a", "=", "-", "b"]);
}

#[test]
fn should_drop_unnamed_groups_with_explicit_capture() {
    let explicit_capture = RegexOptions::EXPLICIT_CAPTURE;
    let patterns = ["(-)", "(?<d>-)"];
    let [unnamed_parts, named_parts] =
        patterns.map(|pattern| split("a-b", pattern, explicit_capture));

    assert_eq!(unnamed_parts, ["a", "b"]);
    assert_eq!(named_parts, ["a", "-", "b"]);
}

#[test]
fn should_apply_the_options() {
    let cases = [
        ("xabcx", "ABC", RegexOptions::IGNORE_CASE),
        ("xabcx", "ABC", NONE),
        ("a\nb\nc", "^b$", RegexOptions::MULTILINE),
        ("a\nb", "a.b", RegexOptions::SINGLELINE),
        ("ab", "a b", RegexOptions::IGNORE_PATTERN_WHITESPACE),
    ];
    let [
        case_insensitive_match,
        case_sensitive_match,
        multiline_match,
        singleline_match,
        whitespace_match,
    ] = cases.map(|(input, pattern, options)| is_match(input, pattern, options));

    assert!(case_insensitive_match);
    assert!(!case_sensitive_match);
    assert!(multiline_match);
    assert!(singleline_match);
    assert!(whitespace_match);
}

#[test]
fn should_apply_inline_options() {
    let inputs = ["aBc", "aBC"];
    let [enabled_option_match, disabled_option_match] =
        inputs.map(|input| is_match(input, "a(?i)b(?-i)c", NONE));

    assert!(enabled_option_match);
    assert!(!disabled_option_match);
}

#[test]
fn should_read_patterns_like_dotnet() {
    let cases = [
        ("ab\n", "b$"),
        ("ab\n\n", "b$"),
        ("a{,2}", r"a{,2}"),
        ("b", "[a-z-[aeiou]]"),
        ("e", "[a-z-[aeiou]]"),
        ("&", "[&&]"),
        ("aa", r"(a)\1"),
        ("abab", r"(?<x>a)(b)\k<x>\1"),
        ("cd", "(?(a)ab|cd)"),
        ("ad", "(?(a)ab|cd)"),
    ];
    let [
        final_newline_match,
        double_newline_match,
        literal_braces,
        remaining_member_match,
        subtracted_member_match,
        ampersands,
        backreference,
        named_backreference,
        false_branch_match,
        no_branch_match,
    ] = cases.map(|(input, pattern)| is_match(input, pattern, NONE));

    assert!(final_newline_match);
    assert!(!double_newline_match);
    assert!(literal_braces);
    assert!(remaining_member_match);
    assert!(!subtracted_member_match);
    assert!(ampersands);
    assert!(backreference);
    assert!(named_backreference);
    assert!(false_branch_match);
    assert!(!no_branch_match);
}

#[test]
fn should_match_a_conditional_on_a_named_group() {
    let engine = NativeRegexEngine::default();
    let found_matches = engine.matches("ab c", "(?<x>a)(?(x)b|c)", NONE);

    assert_eq!(
        found_matches,
        Ok(vec![Match {
            index: 0,
            value: "ab".into()
        }])
    );
}

#[test]
fn should_count_match_indices_in_utf16_units() {
    let engine = NativeRegexEngine::default();
    let found_matches = engine.matches("aé😀b😀", "😀|b", NONE).expect("matches");
    let indices: Vec<usize> = found_matches
        .iter()
        .map(|regex_match| regex_match.index)
        .collect();

    assert_eq!(indices, [2, 4, 5]);
}

#[test]
fn should_give_invalid_patterns_dotnet_messages() {
    let engine = NativeRegexEngine::default();
    let result = engine.is_match("", "a**", NONE);

    assert_eq!(
        result,
        Err(RegexError::Failure(
            "parsing \"a**\" - Nested quantifier *.".into()
        ))
    );
}

#[test]
fn should_use_lookbehind_captures_in_backreferences() {
    let engine = NativeRegexEngine::default();
    let cases = [
        ("<#abc>xx<#abc>", r"(?<=(<#\w{3}>)[^<]*)\1", "<#abc>xxQ"),
        ("abab", r"(?<=(ab).*)\1", "abQ"),
        ("aXbX", "(?<=a[^X]*)X", "aQbX"),
    ];

    for (input, pattern, expectation) in cases {
        assert_eq!(
            engine.replace(input, pattern, "Q", NONE),
            Ok(expectation.to_owned())
        );
    }
}

#[test]
fn should_match_lookbehind_bodies_right_to_left() {
    let engine = NativeRegexEngine::default();
    let cases = [
        ("aab", r"(?<=\1(a))b", "[$1]", "aa[a]"),
        ("abab", r"(?<=(ab)\1)", "Q", "abab"),
        ("aaaab", r"(?<=(a+)(a+))b", "[$1|$2]", "aaaa[a|aaa]"),
        ("abc!", r"(?<=(\w){2})!", "[$1]", "abc[b]"),
        (
            "<#f00>█<#f00>█<#0f0>█<#0f0>█<#f00>█",
            DUPLICATE_TAG_PATTERN,
            "",
            "<#f00>██<#0f0>██<#f00>█",
        ),
    ];

    for (input, pattern, replacement, expectation) in cases {
        assert_eq!(
            engine.replace(input, pattern, replacement, NONE),
            Ok(expectation.to_owned())
        );
    }
}

#[test]
fn should_replace_back_referenced_lookbehinds_on_long_input() {
    let engine = NativeRegexEngine::default();
    let input = create_colour_grid(78, 128);
    let output = engine
        .replace(&input, DUPLICATE_TAG_PATTERN, "", NONE)
        .expect("replaces within the backtrack limit");

    assert_eq!(input.encode_utf16().count(), 69_965);
    assert_eq!(output.encode_utf16().count(), 49_805);
}

#[test]
fn should_stop_at_the_first_lookbehind_match_within_the_backtrack_limit() {
    let engine = NativeRegexEngine::default();
    let pattern = r"(a)(?<=\1\w*?(?=\w{2})(?:(?:\w{1,2}|(?:\w.{2}[ab]+?|ab)*)+[ab]*?){2})";

    assert_eq!(
        engine.replace("ccaaabébba", pattern, "[$1]", NONE),
        Ok("cc[a][a][a]bébb[a]".to_owned())
    );
}

#[test]
fn should_report_unsupported_variable_lookbehind() {
    let engine = NativeRegexEngine::default();
    let result = engine.is_match("abbbcd", "(?<=a(?>b*)c)d", NONE);

    let Err(RegexError::NativeLimit(message)) = result else {
        panic!("an atomic variable lookbehind reports its unsupported feature");
    };

    assert!(message.contains("Variable length lookbehinds with fancy features"));
}

#[test]
fn should_time_out_on_catastrophic_patterns() {
    let engine = NativeRegexEngine::default();
    let input = format!("{}b", "a".repeat(40));
    let result = engine.is_match(&input, "(a|aa)+(?=b)c", NONE);

    assert_eq!(result, Err(RegexError::Timeout));
}
