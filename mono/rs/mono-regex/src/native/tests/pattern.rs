#[path = "support/pattern.rs"]
mod support;

use support::{NONE, expect_rejection_reason, to_source};

use super::translate;
use crate::RegexOptions;
use crate::native::error::Reason;

#[test]
fn should_translate_anchors_like_dotnet() {
    let patterns = [
        ("^a$", NONE),
        ("^a$", RegexOptions::MULTILINE),
        (r"a\Z", NONE),
    ];
    let [anchors, multiline, end] = patterns.map(|(pattern, options)| to_source(pattern, options));

    assert_eq!(anchors, r"\Aa(?=\n?\z)");
    assert_eq!(multiline, "(?m:^)a(?m:$)");
    assert_eq!(end, r"a(?=\n?\z)");
}

#[test]
fn should_translate_the_options() {
    let patterns = [
        ("a.", RegexOptions::SINGLELINE),
        ("(a)", RegexOptions::EXPLICIT_CAPTURE),
        ("a b # c", RegexOptions::IGNORE_PATTERN_WHITESPACE),
        ("[a b]", RegexOptions::IGNORE_PATTERN_WHITESPACE),
        ("ab", RegexOptions::IGNORE_CASE),
    ];
    let [
        singleline,
        explicit_capture,
        whitespace,
        class_whitespace,
        ignore_case,
    ] = patterns.map(|(pattern, options)| to_source(pattern, options));

    assert_eq!(singleline, "a(?s:.)");
    assert_eq!(explicit_capture, "(?:a)");
    assert_eq!(whitespace, "ab");
    assert_eq!(class_whitespace, r"[a\ b]");
    assert_eq!(ignore_case, "(?i)ab");
}

#[test]
fn should_translate_quantifiers_like_dotnet() {
    let patterns = ["x{,2}y{", "a{2}b{1,}c{0,1}?", "a(?#c)*"];
    let [literal_braces, counted_quantifiers, comment_quantifier] =
        patterns.map(|pattern| to_source(pattern, NONE));

    assert_eq!(literal_braces, r"x\{,2\}y\{");
    assert_eq!(counted_quantifiers, "a{2}b+c??");
    assert_eq!(comment_quantifier, "a*");
}

#[test]
fn should_translate_character_classes_like_dotnet() {
    let patterns = [
        "[a-z-[aeiou]]",
        "[^a-z-[x]]",
        "[a&&b~~-]",
        "[[]",
        r"[\w\W\d]",
        r"\w",
    ];
    let [
        subtraction,
        negated_subtraction,
        operators,
        bracket,
        shorthands,
        word,
    ] = patterns.map(|pattern| to_source(pattern, NONE));

    assert_eq!(subtraction, "[[a-z]--[aeiou]]");
    assert_eq!(negated_subtraction, "[[^a-z]--[x]]");
    assert_eq!(operators, r"[a\&\&b\~\~\-]");
    assert_eq!(bracket, r"[\[]");
    assert_eq!(
        shorthands,
        r"[\p{L}\p{Mn}\p{Nd}\p{Pc}[^\p{L}\p{Mn}\p{Nd}\p{Pc}]\d]"
    );
    assert_eq!(word, r"[\p{L}\p{Mn}\p{Nd}\p{Pc}]");
}

#[test]
fn should_translate_escapes_and_literals_like_dotnet() {
    let patterns = [r"\x41\u00e9\0\cA", r"\uD83D\uDE00", r"\10\101", "<a>"];
    let [escapes, surrogates, octal, angle_brackets] =
        patterns.map(|pattern| to_source(pattern, NONE));

    assert_eq!(escapes, r"Aé\x{0}\x{1}");
    assert_eq!(surrogates, "😀");
    assert_eq!(octal, r"\x{8}A");
    assert_eq!(angle_brackets, "<a>");
}

#[test]
fn should_scope_inline_options_like_dotnet() {
    let patterns = ["a(?i)b(?-i:c)", "(?i:a)b", "(a(?i)b|c)d"];
    let [inline_switch, group, alternation] = patterns.map(|pattern| to_source(pattern, NONE));

    assert_eq!(inline_switch, "a(?i:b)(?:c)");
    assert_eq!(group, "(?:(?i:a))b");
    assert_eq!(alternation, "(a(?i:b)|(?i:c))d");
}

#[test]
fn should_renumber_named_backreferences() {
    let pattern = "(?<x>a)(b)\\k<x>\\1";
    let translated_source = to_source(pattern, NONE);

    assert_eq!(translated_source, r"(a)(b)\k<1>\k<2>");
}

#[test]
fn should_translate_conditionals_like_dotnet() {
    let patterns = [
        "(?(1)a|b)(c)",
        "(?(a)b|c)",
        "(?(?!a)b)",
        "(?(1)(?i)b|)(a)",
        "(?(a)(b(?i)c))",
    ];
    let [
        group_condition,
        expression_condition,
        lookahead_condition,
        inline_option,
        nested_option,
    ] = patterns.map(|pattern| to_source(pattern, NONE));

    assert_eq!(group_condition, "(?(1)a|b)(c)");
    assert_eq!(expression_condition, "(?((?=(?:a)))b|c)");
    assert_eq!(lookahead_condition, "(?((?=(?!a)))b)");
    assert_eq!(inline_option, "(?(1)(?i:b)|)(a)");
    assert_eq!(nested_option, "(?((?=(?:a)))(b(?i:c)))");
}

#[test]
fn should_number_groups_like_dotnet() {
    let pattern = "(?<x>a)(b)(?<y>c)(d)";
    let groups = translate(pattern, RegexOptions::empty())
        .expect("translates")
        .groups;

    assert_eq!(groups.find_index(1), Some(2));
    assert_eq!(groups.find_index(2), Some(4));
    assert_eq!(groups.find_number("x"), Some(3));
    assert_eq!(groups.find_index(3), Some(1));
    assert_eq!(groups.find_number("y"), Some(4));
    assert_eq!(groups.last_number(), 4);
}

#[test]
fn should_number_a_name_after_explicit_numbers() {
    let pattern = "(?<2>a)(b)(?<x>c)";
    let groups = translate(pattern, RegexOptions::empty())
        .expect("translates")
        .groups;

    assert_eq!(groups.find_number("x"), Some(3));
}

#[test]
fn should_reject_unbalanced_parens_like_dotnet() {
    let patterns = ["(", ")"];
    let [unclosed_paren, unopened_paren] = patterns.map(expect_rejection_reason);

    assert_eq!(unclosed_paren, Reason::NotEnoughParens);
    assert_eq!(unopened_paren, Reason::TooManyParens);
}

#[test]
fn should_reject_misplaced_quantifiers_like_dotnet() {
    let patterns = [
        "*a", "a|*", "a*(?i)*", "a**", "a*(?#c)+", "a{2}{3}", "a{3,2}",
    ];
    let [
        leading_quantifier,
        alternation_quantifier,
        option_quantifier,
        nested_quantifier,
        comment_quantifier,
        nested_braces,
        range,
    ] = patterns.map(expect_rejection_reason);

    assert_eq!(leading_quantifier, Reason::QuantifyAfterNothing);
    assert_eq!(alternation_quantifier, Reason::QuantifyAfterNothing);
    assert_eq!(option_quantifier, Reason::QuantifyAfterNothing);
    assert_eq!(nested_quantifier, Reason::NestedQuantify('*'));
    assert_eq!(comment_quantifier, Reason::NestedQuantify('+'));
    assert_eq!(nested_braces, Reason::NestedQuantify('{'));
    assert_eq!(range, Reason::IllegalRange);
}

#[test]
fn should_reject_malformed_classes_like_dotnet() {
    let patterns = ["[a", "*[a", "[z-a]", r"[a-\d]", "[a-[b]c]"];
    let [
        unterminated_class,
        leading_quantifier,
        reversed_range,
        shorthand_range,
        subtraction,
    ] = patterns.map(expect_rejection_reason);

    assert_eq!(unterminated_class, Reason::UnterminatedBracket);
    assert_eq!(leading_quantifier, Reason::UnterminatedBracket);
    assert_eq!(reversed_range, Reason::ReversedCharRange);
    assert_eq!(shorthand_range, Reason::BadClassInCharRange('d'));
    assert_eq!(subtraction, Reason::SubtractionMustBeLast);
}

#[test]
fn should_reject_malformed_escapes_like_dotnet() {
    let patterns = [
        r"*\q", r"a\", r"\q", r"\x4", r"\c", r"\p{L", r"\pL", r"\pLu}", r"\uD83D",
    ];
    let [
        leading_quantifier,
        trailing_backslash,
        unknown_escape,
        short_hex,
        missing_control,
        unclosed_category,
        bare_category,
        unopened_category,
        lone_surrogate,
    ] = patterns.map(expect_rejection_reason);

    assert_eq!(leading_quantifier, Reason::UnrecognizedEscape('q'));
    assert_eq!(trailing_backslash, Reason::IllegalEndEscape);
    assert_eq!(unknown_escape, Reason::UnrecognizedEscape('q'));
    assert_eq!(short_hex, Reason::TooFewHex);
    assert_eq!(missing_control, Reason::MissingControl);
    assert_eq!(unclosed_category, Reason::IncompleteSlashP);
    assert_eq!(bare_category, Reason::IncompleteSlashP);
    assert_eq!(unopened_category, Reason::MalformedSlashP);
    assert_eq!(lone_surrogate, Reason::LoneSurrogate);
}

#[test]
fn should_reject_undefined_references_like_dotnet() {
    let patterns = [r"\2(a)", r"\k<x>", r"\k"];
    let [number, name, bare_reference] = patterns.map(expect_rejection_reason);

    assert_eq!(number, Reason::UndefinedBackref(2));
    assert_eq!(name, Reason::UndefinedNameRef("x".into()));
    assert_eq!(bare_reference, Reason::MalformedNameRef);
}

#[test]
fn should_reject_malformed_groups_like_dotnet() {
    let patterns = [
        "(?<0>a)",
        "(?<a!>a)",
        "(?'a'=b)(?'=b)",
        "(?Q)",
        "(?#a",
        "(?<a-",
    ];
    let [
        zero_number,
        invalid_name,
        empty_name,
        unknown_group,
        unterminated_comment,
        unterminated_balance,
    ] = patterns.map(expect_rejection_reason);

    assert_eq!(zero_number, Reason::CapnumNotZero);
    assert_eq!(invalid_name, Reason::InvalidGroupName);
    assert_eq!(empty_name, Reason::UnrecognizedGroup);
    assert_eq!(unknown_group, Reason::UnrecognizedGroup);
    assert_eq!(unterminated_comment, Reason::UnterminatedComment);
    assert_eq!(unterminated_balance, Reason::UnrecognizedGroup);
}

#[test]
fn should_reject_malformed_conditionals_like_dotnet() {
    let patterns = [
        "(?(1)a|b|c)(d)",
        "(?(2)a)(b)",
        "(?(2a)b)",
        "(?(?<x>a)b)",
        "(?(?#a)b)",
        "(?(?i)a|b)",
        "(?(a)(?i:b))",
    ];
    let [
        alternates,
        undefined_group,
        malformed_reference,
        capture,
        comment,
        inline_option,
        option_group,
    ] = patterns.map(expect_rejection_reason);

    assert_eq!(alternates, Reason::TooManyAlternates);
    assert_eq!(undefined_group, Reason::UndefinedReference(2));
    assert_eq!(malformed_reference, Reason::MalformedReference(2));
    assert_eq!(capture, Reason::AlternationCantCapture);
    assert_eq!(comment, Reason::AlternationCantHaveComment);
    assert_eq!(inline_option, Reason::UnrecognizedGroup);
    assert_eq!(option_group, Reason::UnrecognizedGroup);
}

#[test]
fn should_reject_balancing_groups() {
    let patterns = ["(?<a-b>x)", "(?<b>x)(?<a-b>y)", "(?<-1>x)(y)"];
    let [undefined_name, named_balance, numbered_balance] = patterns.map(expect_rejection_reason);

    assert_eq!(undefined_name, Reason::UndefinedNameRef("b".into()));
    assert_eq!(named_balance, Reason::BalancingGroup);
    assert_eq!(numbered_balance, Reason::BalancingGroup);
}

#[test]
fn should_reject_duplicate_groups() {
    let patterns = ["(?<x>a)(?<x>b)", "(?<1>a)(b)"];
    let [named_duplicate, numbered_duplicate] = patterns.map(expect_rejection_reason);

    assert_eq!(named_duplicate, Reason::DuplicateGroup("x".into()));
    assert_eq!(numbered_duplicate, Reason::DuplicateGroup("1".into()));
}

#[test]
fn should_describe_a_rejection_like_dotnet() {
    let pattern = "(";
    let error = translate(pattern, RegexOptions::empty()).expect_err("rejected");

    assert_eq!(error.to_string(), "parsing \"(\" - Not enough )'s.");
}
