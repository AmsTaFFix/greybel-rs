use greybel_transpiler::{BeautifyOptions, BuildMode, TranspileOptions, Transpiler, UglifyOptions};

use crate::support::greybel::create_fixtures;

const COMMENT_WORDS: &[&str] = &[
    "header",
    "after",
    "before",
    "between",
    "inside",
    "trailing",
    "only a comment",
    "first line",
    "last line",
    "end of loop",
    "block comment",
    "final comment",
];

fn read_fixture(name: &str) -> String {
    std::fs::read_to_string(create_fixtures().path().join("beautify").join(name))
        .expect("beautify fixture")
}

fn create_options(mode: BuildMode, dev_mode: bool) -> TranspileOptions {
    TranspileOptions {
        mode,
        dev_mode,
        retain_multiline_strings: true,
        ..TranspileOptions::default()
    }
}

fn create_formatter_options() -> TranspileOptions {
    create_options(BuildMode::Beautify(BeautifyOptions::default()), true)
}

fn transpile(source: &str, options: &TranspileOptions) -> String {
    Transpiler::new(options)
        .transpile(source)
        .expect("a transpiled script")
}

#[test]
fn should_format_comments_in_every_position_to_themselves() {
    let source = read_fixture("comments.src");

    assert_eq!(transpile(&source, &create_formatter_options()), source);
}

#[test]
fn should_keep_comments_when_beautifying_twice() {
    let source = read_fixture("comments.src");
    let options = create_options(BuildMode::Beautify(BeautifyOptions::default()), false);
    let output = transpile(&source, &options);

    assert_eq!(transpile(&output, &options), output);
    assert_eq!(
        output,
        source.replace(
            "/* multi-line\nblock comment */",
            "// multi-line\n// block comment"
        )
    );
}

#[test]
fn should_format_messy_comments() {
    let source = read_fixture("messy-comments.src");
    let reference = read_fixture("messy-comments.expected.src");
    let output = transpile(&source, &create_formatter_options());

    assert_eq!(output, reference);
    assert_eq!(transpile(&output, &create_formatter_options()), output);
}

#[test]
fn should_drop_comments_in_default_and_uglify_builds() {
    let source = read_fixture("comments.src");

    for mode in [
        BuildMode::Default,
        BuildMode::Uglify(UglifyOptions::default()),
    ] {
        let output = transpile(&source, &create_options(mode, false));

        for word in COMMENT_WORDS {
            assert!(!output.contains(word), "{word:?} in {output}");
        }

        assert!(output.contains("// not a comment"), "{output}");
    }
}

#[test]
fn should_keep_comments_after_class_and_switch_headers_and_ends() {
    let source = "x = 1\nclass Foo // after class\n\ty = 1 // in class\nend class // after end class\nswitch x // after switch\n\tcase 1\n\t\tprint 1 // in case\nend switch // after end switch";

    assert_eq!(transpile(source, &create_formatter_options()), source);
}

#[test]
fn should_format_a_bare_return_without_a_trailing_space() {
    let source = "f = function(x)\n\tif x then return\n\treturn x + 1\nend function\ng = function\n\treturn\nend function";

    assert_eq!(transpile(source, &create_formatter_options()), source);
}

#[test]
fn should_format_directive_comment_forms_without_changes() {
    let source = "//include \"a.src\"\n//include_once \"e.src\"\n//import b from \"b.src\"\n#include \"c.src\";\n#include_once \"f.src\";\n#import d from \"d.src\";";

    assert_eq!(transpile(source, &create_formatter_options()), source);
}
