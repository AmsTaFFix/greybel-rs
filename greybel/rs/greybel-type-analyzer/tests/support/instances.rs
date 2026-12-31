use greybel_type_analyzer::{Analyzer, Dialect};

use crate::support::{PATH, parse_markers, uri, with_document};

pub fn hovers(source: &str) -> Vec<Option<String>> {
    let (source, positions) = parse_markers(source);
    let workspace = with_document(Dialect::MiniScript, &source);

    positions
        .into_iter()
        .map(|position| {
            Analyzer::new(&workspace)
                .hover(&uri(PATH), position)
                .map(|hover| hover.text)
        })
        .collect()
}
