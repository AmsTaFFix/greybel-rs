use std::fmt::Display;

use greybel_core::MAX_NODE_DEPTH;

#[must_use]
pub fn create_nested_programs(depth: usize) -> Vec<(&'static str, String)> {
    vec![
        (
            "parentheses",
            format!("x = {}1{}", "(".repeat(depth), ")".repeat(depth)),
        ),
        (
            "lists",
            format!("x = {}{}", "[".repeat(depth), "]".repeat(depth)),
        ),
        (
            "maps",
            format!("x = {}1{}", "{\"a\": ".repeat(depth), "}".repeat(depth)),
        ),
        ("members", format!("a = {{}}\nx = a{}", ".b".repeat(depth))),
        ("indexes", format!("a = {{}}\nx = a{}", "[0]".repeat(depth))),
        (
            "calls",
            format!(
                "f = @print\nx = {}{}",
                "f(".repeat(depth),
                ")".repeat(depth)
            ),
        ),
        (
            "ifs",
            format!(
                "{}x = 1\n{}",
                "if 1 then\n".repeat(depth),
                "end if\n".repeat(depth)
            ),
        ),
        (
            "functions",
            format!(
                "{}x = 1\n{}",
                "f = function\n".repeat(depth),
                "end function\n".repeat(depth)
            ),
        ),
    ]
}

pub const CHAIN_LENGTH: usize = 20_000;

/// Left-associative chains have no nesting limit, as in Grey Hack.
#[must_use]
pub fn create_operator_chains(length: usize) -> Vec<(&'static str, String)> {
    vec![
        ("additions", format!("x = 1{}", " + 1".repeat(length))),
        (
            "concatenations",
            format!("x = \"a\"{}", " + char(10) + \"b\"".repeat(length / 2)),
        ),
        (
            "arithmetic",
            format!("x = 1{}", " + 2 * 3 - 4 / 2 % 3".repeat(length / 5)),
        ),
        ("powers", format!("x = 1{}", " ^ 1".repeat(length))),
        (
            "conditions",
            format!("x = 1{}", " and 1 or 0".repeat(length / 2)),
        ),
        (
            "if conditions",
            format!(
                "a = 1\nif a == 0{} then\n  print(a)\nend if\nwhile a{}\n  a = 0\nend while",
                " or a == 1 and a".repeat(length / 2),
                " and a".repeat(length),
            ),
        ),
        (
            "function bodies",
            format!(
                "f = function(a)\n  return a{}\nend function\nf(1)",
                " + a".repeat(length)
            ),
        ),
        (
            "value expressions",
            format!(
                "a = null\nx = (a ?? 1){0}\ny = 1{0} + (a ?? 2)\nz = (a?.len ?? 0){0}",
                " + 1".repeat(length),
            ),
        ),
        (
            "calls",
            format!(
                "f = function(a)\n  return a\nend function\nx = f(1){}",
                " + f(1)".repeat(length)
            ),
        ),
    ]
}

/// The wrappers in [`create_nested_programs`] add about eight parser levels.
pub const MAX_ACCEPTED_DEPTH: usize = MAX_NODE_DEPTH - 8;

#[must_use]
pub fn create_programs_at_max_depth() -> Vec<(&'static str, String)> {
    create_nested_programs(MAX_ACCEPTED_DEPTH)
}

pub fn assert_no_failures<T, E: Display>(
    outcomes: impl IntoIterator<Item = (impl Display, Result<T, E>)>,
) {
    let failures: Vec<String> = outcomes
        .into_iter()
        .filter_map(|(shape, outcome)| outcome.err().map(|error| format!("{shape}: {error}")))
        .collect();

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
