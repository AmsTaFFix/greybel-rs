use greybel_core::{ColumnSettings, Position};
use greybel_documents::Uri;
use greybel_symbols::annotations::{ANY, BOOL, BOOLEAN, NEVER, UNKNOWN};
use meta_utils::{Signature, TypeLookup};

use super::{Hover, HoverKind};
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::annotation::type_name_at;
use crate::model::{DocumentIndex, Documentation, TypeNameKind};

impl Analyzer<'_> {
    pub(super) fn type_hover(self, uri: &Uri, position: Position) -> Option<Hover> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let span = type_name_at(ast, offset)?;
        let range = ast.lines().range(span, ColumnSettings::default());
        let hovers = self
            .entry_analyses(file)
            .into_iter()
            .filter_map(|(entry, analysis, document)| {
                let (text, description) = Self::describe_type(analysis, document, ast.slice(span))?;

                Some((
                    entry,
                    Hover {
                        range,
                        text,
                        kind: HoverKind::Signature,
                        documentation: description.map(|description| Documentation {
                            description: Some(description),
                            ..Documentation::default()
                        }),
                    },
                ))
            })
            .collect();

        self.merge_hovers(hovers)
    }

    fn describe_type(
        analysis: &Analysis,
        document: DocumentIndex,
        name: &str,
    ) -> Option<(String, Option<String>)> {
        let model = analysis.model();
        let notation = analysis
            .notation_in(analysis.types())
            .qualify_for_document(document);
        let scope = model.type_scope();

        if let Some(id) = scope.find(document, name) {
            let declaration = scope.get(id);
            let label = scope.display_name(document, id);

            if let Some(custom) = declaration.map.and_then(|map| model.custom_type_of(map)) {
                let parameters = if custom.type_parameters.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", custom.type_parameters.join(", "))
                };
                let text = match notation.custom_type_content(custom.map) {
                    Some(content) => format!("type {label}{parameters} {content}"),
                    None => format!("type {label}{parameters}"),
                };

                return Some((text, custom.description.clone()));
            }

            if let Some(ty) = declaration.ty {
                let text = match declaration.kind {
                    TypeNameKind::Class => match notation.map_content(ty) {
                        Some(content) => format!("class {label} {content}"),
                        None => format!("class {label}"),
                    },
                    _ => format!("type {label} = {}", notation.display(ty)),
                };
                let description = model
                    .type_definitions()
                    .iter()
                    .find(|definition| {
                        definition.name == name && definition.document == declaration.document
                    })
                    .and_then(|definition| definition.description.clone());

                return Some((text, description));
            }
        }

        let is_known_type = !matches!(analysis.api().lookup_type(name), TypeLookup::Unknown)
            || [ANY, UNKNOWN, NEVER, BOOL, BOOLEAN].contains(&name);

        is_known_type.then(|| {
            let description = analysis
                .api()
                .container()
                .signature(name)
                .and_then(Signature::class_id_description);

            (format!("type {name}"), description)
        })
    }
}
