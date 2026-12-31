use greybel_core::{Ast, Dialect, ParserOptions, SyntaxFeatures, Version};

use crate::support::strict::{GREYBEL_SYNTAX, parses};

#[test]
fn should_parse_greybel_syntax_in_greyscript_only_outside_strict_mode() {
    let accepted_flags: Vec<bool> = GREYBEL_SYNTAX
        .iter()
        .map(|source| parses(source, Dialect::GreyScript, Version::V1_6, false))
        .collect();
    let strict_sources: Vec<&str> = GREYBEL_SYNTAX
        .into_iter()
        .filter(|source| parses(source, Dialect::GreyScript, Version::V1_6, true))
        .collect();

    assert!(
        accepted_flags.iter().all(|is_accepted| *is_accepted),
        "{accepted_flags:?}"
    );
    assert_eq!(strict_sources, Vec::<&str>::new());
}

#[test]
fn should_parse_what_grey_hack_compiles_in_strict_greyscript() {
    let sources = [
        "debugger = 2\nprint debugger",
        "import_code(\"/lib.src\")",
        "x = [1,\n2]",
        "f = function(a = -1, b = \"s\", c = null, d = (2))\nend function",
    ];

    let rejected_sources: Vec<&str> = sources
        .into_iter()
        .filter(|source| !parses(source, Dialect::GreyScript, Version::V1_6, true))
        .collect();

    assert_eq!(rejected_sources, Vec::<&str>::new());
}

/// Grey Hack 0.9.7373 ends a string at a line break and rejects a parameter default it computes into a temporary.
#[test]
fn should_reject_what_grey_hack_no_longer_compiles_in_strict_greyscript() {
    let sources = [
        "f = function(a = 1 + 1)\nend function",
        "f = function(a = b)\nend function",
        "f = function(a = [1])\nend function",
        "f = function(a = {})\nend function",
        "f = function(a = b.c)\nend function",
        "f = function(a = b[0])\nend function",
        "f = function(a = -b)\nend function",
        "f = function(a = function()\nend function)\nend function",
        "s = \"a\nb\"",
    ];

    let accepted_sources: Vec<&str> = sources
        .into_iter()
        .filter(|source| parses(source, Dialect::GreyScript, Version::V1_6, true))
        .collect();

    assert_eq!(accepted_sources, Vec::<&str>::new());
}

/// Grey Hack stores an `@` reference default unevaluated (`ValVar`), which prints as `@g` and is not a function.
#[test]
fn should_accept_expression_defaults_only_outside_strict_mode() {
    let source = "f = function(a = @g, b = @g.k, c = [], d = x[0], e = x)\nend function";

    let accepted_flags = [
        (Dialect::GreyScript, false),
        (Dialect::GreyScript, true),
        (Dialect::Greybel, false),
        (Dialect::Greybel, true),
        (Dialect::MiniScript, false),
    ]
    .map(|(dialect, strict)| parses(source, dialect, Version::V1_6, strict));

    assert_eq!(accepted_flags, [true, false, true, false, false]);
}

#[test]
fn should_parse_compound_assignments_in_strict_mode_from_miniscript_1_6_2() {
    let source = "x = 1\nx += 1";

    let version_results = [Version::V1_6, Version::Latest]
        .map(|version| parses(source, Dialect::MiniScript, version, true));

    assert_eq!(version_results, [false, true]);
}

#[test]
fn should_keep_greybel_syntax_but_not_its_conveniences_in_strict_greybel() {
    let syntax_sources = [
        "x = 5 & 3",
        "x = #line",
        "#include \"/lib.src\"",
        "/* block */\nx = 1",
    ];
    let relaxed_sources = [
        "f = function(a)\nend function\nf(1,)",
        "while true print 1",
        "f = function(a)\nend function\nf(1\n)",
    ];

    let syntax_results =
        syntax_sources.map(|source| parses(source, Dialect::Greybel, Version::Latest, true));
    let relaxed_results =
        relaxed_sources.map(|source| parses(source, Dialect::Greybel, Version::Latest, true));

    assert_eq!(syntax_results, [true; 4]);
    assert_eq!(relaxed_results, [false; 3]);
}

#[test]
fn should_reject_only_the_syntax_features_turned_off() {
    let options = ParserOptions {
        syntax_features: SyntaxFeatures::without_names(["ternary"]),
        ..ParserOptions::new(Dialect::GreyScript)
    };
    let accepts = |source: &str| Ast::parse(source, options.clone()).is_ok();

    assert!(!accepts("x = a ? b : c"));
    assert!(accepts("x = a ?? b"));
    assert!(accepts("x = a?.b"));
}
