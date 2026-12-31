use greybel_type_analyzer::{Analyzer, Dialect};

use super::features::completion_labels;
use super::{PATH, parse_markers, uri, with_document};

pub const ADD_METHODS: [&str; 10] = [
    "add_label",
    "add_button",
    "add_input",
    "add_textarea",
    "add_checkbox",
    "add_dropdown",
    "add_list",
    "add_progress",
    "add_row",
    "add_column",
];

pub fn labels_at(source: &str) -> Vec<String> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::GreyScript, &source);

    completion_labels(&workspace, PATH, positions[0])
}

pub fn labels_with_prefix<'a>(labels: &'a [String], prefixes: &[&str]) -> Vec<&'a str> {
    labels
        .iter()
        .map(String::as_str)
        .filter(|label| prefixes.iter().any(|prefix| label.starts_with(prefix)))
        .collect()
}

pub fn hovers(source: &str) -> Vec<(String, Option<String>)> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::GreyScript, &source);
    let analyzer = Analyzer::new(&workspace);

    positions
        .into_iter()
        .map(|position| {
            let hover = analyzer.hover(&uri(PATH), position).expect("a hover");
            let description = hover
                .documentation
                .and_then(|documentation| documentation.description);

            (hover.text, description)
        })
        .collect()
}
