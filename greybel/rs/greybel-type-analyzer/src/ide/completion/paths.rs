use greybel_core::{ColumnSettings, Position, Span};
use greybel_documents::{PathResolution, Uri};

use super::{CompletionItem, CompletionItemKind};
use crate::analyzer::Analyzer;
use crate::ide::{ImportTarget, RelativePath, TextEdit};

impl Analyzer<'_> {
    pub(super) fn path_completions(
        self,
        uri: &Uri,
        position: Position,
    ) -> Option<Vec<CompletionItem>> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let target = ImportTarget::parse(ast.source(), offset as usize, self.dialect())?;
        let db = self.workspace().db();
        let range = ast.lines().range(
            Span::new(
                u32::try_from(target.start).expect("value fits the target integer type"),
                offset,
            ),
            ColumnSettings::default(),
        );
        let resident = self
            .workspace()
            .files()
            .filter(|&other| other != file && other.text(db).is_some())
            .map(|other| other.uri(db));
        let sidx_uris = self.sidx().map(|(other, _)| other);
        let mut items: Vec<CompletionItem> = resident
            .chain(sidx_uris)
            .filter_map(|other| {
                let relative = RelativePath::resolve(uri, other)?;
                let label = if target.prefix.starts_with('/') {
                    let resolution = &file.project(db).options(db).resolution;
                    let folder = resolution.find_folder(uri)?;
                    let path = PathResolution::strip_folder(folder, other)?;

                    format!("/{path}")
                } else {
                    relative
                };

                label.starts_with(target.prefix).then(|| CompletionItem {
                    text_edit: Some(TextEdit {
                        range,
                        new_text: label.clone(),
                    }),
                    label,
                    kind: CompletionItemKind::File,
                    detail: other.label(),
                    documentation: None,
                    snippet: None,
                    has_deprecation: false,
                })
            })
            .collect();

        items.sort_by(|a, b| a.label.cmp(&b.label));
        items.dedup_by(|a, b| a.label == b.label);

        Some(items)
    }
}
