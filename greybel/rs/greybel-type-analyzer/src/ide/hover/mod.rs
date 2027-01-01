mod node;
mod type_name;

use greybel_core::{Position, Range};
use greybel_documents::{SourceFile, Uri};

use crate::analyzer::Analyzer;
use crate::model::Documentation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    pub range: Range,
    pub text: String,
    pub kind: HoverKind,
    pub documentation: Option<Documentation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HoverKind {
    #[default]
    Signature,
    Sentence,
}

impl Analyzer<'_> {
    #[must_use]
    pub fn hover(&self, uri: &Uri, position: Position) -> Option<Hover> {
        if let Some(hover) = self.import_hover(uri, position) {
            return Some(hover);
        }

        if let Some(hover) = self.envar_hover(uri, position) {
            return Some(hover);
        }

        if let Some(hover) = self.type_hover(uri, position) {
            return Some(hover);
        }

        let hovers = self
            .ide_type_contexts(uri, position)
            .into_iter()
            .filter_map(|(entry, context)| Some((entry, context.hover()?)))
            .collect();

        self.merge_hovers(hovers)
    }

    fn merge_hovers(self, hovers: Vec<(SourceFile, Hover)>) -> Option<Hover> {
        let mut variants: Vec<(Hover, Vec<SourceFile>)> = Vec::new();

        for (entry, hover) in hovers {
            match variants
                .iter_mut()
                .find(|(variant, _)| variant.text == hover.text)
            {
                Some((_, entries)) => entries.push(entry),
                None => variants.push((hover, vec![entry])),
            }
        }

        if variants.len() < 2 {
            return variants.pop().map(|(hover, _)| hover);
        }

        let text = variants
            .iter()
            .map(|(hover, entries)| format!("{} {}", hover.text, self.describe_programs(entries)))
            .collect::<Vec<String>>()
            .join("\n");
        let has_shared_documentation = variants
            .windows(2)
            .all(|pair| pair[0].0.documentation == pair[1].0.documentation);
        let (first, _) = variants.swap_remove(0);

        Some(Hover {
            text,
            documentation: first.documentation.filter(|_| has_shared_documentation),
            ..first
        })
    }
}
