#[path = "support/replacement.rs"]
mod support;

use support::{replace, to_template};

#[test]
fn should_translate_replacements_to_templates() {
    let cases = [
        ("(a)(b)", "$2$1x"),
        ("(?<n>a)(b)", "${n}$1"),
        ("(a)", "$10 $x ${y} $"),
        ("a", "$$|$&|$_"),
    ];
    let [
        numbered_groups,
        named_group,
        unknown_groups,
        special_patterns,
    ] = cases.map(|(pattern, replacement)| to_template(pattern, replacement));

    assert_eq!(numbered_groups.as_deref(), Some("${2}${1}x"));
    assert_eq!(named_group.as_deref(), Some("${1}${2}"));
    assert_eq!(unknown_groups.as_deref(), Some("$$10 $$x $${y} $$"));
    assert_eq!(special_patterns.as_deref(), Some("$$|${0}|in$$put"));
}

#[test]
fn should_not_template_the_text_before_the_match() {
    let (pattern, replacement) = ("a", "$`");
    let translated_template = to_template(pattern, replacement);

    assert_eq!(translated_template, None);
}

#[test]
fn should_substitute_groups_like_dotnet() {
    let cases = [
        ("(a)(b)", "xaby", "$2$1"),
        ("(a)", "a", "$1a"),
        ("(a)", "a", "$10"),
        ("(?<x>a)", "a", "[${x}]"),
        ("a", "a", "${nope}"),
        ("(?<x>a)(b)", "ab", "$1$2"),
    ];
    let [
        swapped_groups,
        group_with_suffix,
        unknown_number,
        named_group,
        unknown_name,
        number_after_name,
    ] = cases.map(|(pattern, input, replacement)| replace(pattern, input, replacement));

    assert_eq!(swapped_groups, "xbay");
    assert_eq!(group_with_suffix, "aa");
    assert_eq!(unknown_number, "$10");
    assert_eq!(named_group, "[a]");
    assert_eq!(unknown_name, "${nope}");
    assert_eq!(number_after_name, "ba");
}

#[test]
fn should_substitute_special_patterns_like_dotnet() {
    let cases = [
        ("b", "abc", "[$`|$&|$']"),
        ("b", "abc", "$$"),
        ("b", "abc", "$_"),
        ("(a)(b)", "ab", "$+"),
        ("b", "abc", "$x$"),
    ];
    let [
        surrounding_text,
        dollar,
        full_input,
        last_group,
        literal_text,
    ] = cases.map(|(pattern, input, replacement)| replace(pattern, input, replacement));

    assert_eq!(surrounding_text, "a[a|b|c]c");
    assert_eq!(dollar, "a$c");
    assert_eq!(full_input, "aabcc");
    assert_eq!(last_group, "b");
    assert_eq!(literal_text, "a$x$c");
}
