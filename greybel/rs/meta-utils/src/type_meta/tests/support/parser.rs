use super::super::parse;

pub(super) fn format_parsed_type(text: &str) -> String {
    parse(text).map_or_else(|error| format!("error: {error}"), |meta| meta.to_string())
}

pub(super) fn format_nested_type(depth: usize) -> String {
    format!("{}number{}", "list<".repeat(depth), ">".repeat(depth))
}
