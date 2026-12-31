use greybel_type_analyzer::{Analyzer, CompletionItemKind, Dialect};

use super::{PATH, parse_markers, uri, with_document};

pub fn keyword_labels(source: &str) -> Vec<String> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::Greybel, &source);

    Analyzer::new(&workspace)
        .completions(&uri(PATH), positions[0])
        .into_iter()
        .filter(|item| {
            matches!(
                item.kind,
                CompletionItemKind::Keyword | CompletionItemKind::Snippet
            )
        })
        .map(|item| item.label)
        .collect()
}

pub fn snippet(source: &str, label: &str) -> Option<String> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::Greybel, &source);

    Analyzer::new(&workspace)
        .completions(&uri(PATH), positions[0])
        .into_iter()
        .find(|item| item.label == label && item.kind == CompletionItemKind::Snippet)?
        .snippet
}

pub fn labels_at(source: &str) -> Vec<String> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::GreyScript, &source);

    Analyzer::new(&workspace)
        .completions(&uri(PATH), positions[0])
        .into_iter()
        .map(|item| item.label)
        .collect()
}
