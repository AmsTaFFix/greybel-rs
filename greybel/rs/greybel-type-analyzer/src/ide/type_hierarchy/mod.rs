mod types;

use greybel_core::{Ast, ColumnSettings, Position};
use greybel_documents::Uri;
pub use types::TypeHierarchyItem;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::SymbolKind;
use crate::model::{DocumentIndex, MapId};

impl<'w> Analyzer<'w> {
    /// The classes and declared types at this position, to start browsing their hierarchy from. The parent this
    /// item names, if any, is in this same file's own text, so its own analysis alone is read.
    #[must_use]
    pub fn prepare_type_hierarchy(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        let Some((analysis, document, ast, offset)) = self.hierarchy_analysis(uri, position)
        else {
            return Vec::new();
        };

        Self::hierarchy_maps_at(analysis, document, ast, offset)
            .into_iter()
            .filter_map(|map| self.hierarchy_item(analysis, map))
            .collect()
    }

    /// The base class, or `@extends` type, this item names directly — in this same file's own text.
    #[must_use]
    pub fn supertypes(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        let Some((analysis, document, ast, offset)) = self.hierarchy_analysis(uri, position)
        else {
            return Vec::new();
        };

        Self::hierarchy_maps_at(analysis, document, ast, offset)
            .into_iter()
            .flat_map(|map| analysis.model().direct_super_maps(analysis.types(), map))
            .filter_map(|map| self.hierarchy_item(analysis, map))
            .collect()
    }

    /// The classes and declared types that directly extend this item — the one program(s) a search for its own
    /// name reads, since a direct subtype names its parent in its own text.
    #[must_use]
    pub fn subtypes(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        let Some((analysis, document, ast, offset)) = self.hierarchy_analysis(uri, position)
        else {
            return Vec::new();
        };
        let maps = Self::hierarchy_maps_at(analysis, document, ast, offset);
        let mut items = Vec::new();

        for (declaring_file, name) in maps
            .iter()
            .filter_map(|&map| Analyzer::declaring_name(analysis, map))
        {
            for (analysis, _, map) in self.named_hierarchy_maps(declaring_file, &name) {
                for descendant in analysis.model().direct_sub_maps(analysis.types(), map) {
                    if let Some(item) = self.hierarchy_item(analysis, descendant)
                        && !items.contains(&item)
                    {
                        items.push(item);
                    }
                }
            }
        }

        items
    }

    fn hierarchy_analysis(
        self,
        uri: &Uri,
        position: Position,
    ) -> Option<(&'w Analysis, DocumentIndex, &'w Ast, u32)> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let analysis = self.file_analysis(file)?;
        let document = analysis.document(file)?;

        Some((analysis, document, ast, offset))
    }

    fn hierarchy_item(self, analysis: &Analysis, map: MapId) -> Option<TypeHierarchyItem> {
        let model = analysis.model();
        let (name, kind, document, range) = if let Some(custom) = model.custom_type_of(map) {
            (
                custom.name.clone(),
                SymbolKind::Type,
                custom.document,
                custom.span,
            )
        } else {
            let id = model.class_declaration(map)?;
            let declaration = model.type_scope().get(id);

            (
                declaration.name.clone(),
                SymbolKind::Class,
                declaration.document,
                declaration.span,
            )
        };
        let file = *analysis.documents().get(document as usize)?;
        let db = self.workspace().db();
        let ast = file.parse(db).ast()?;
        let selection_range = Self::narrow_to_name(ast, range, &name);

        Some(TypeHierarchyItem {
            name,
            kind,
            uri: file.uri(db).clone(),
            range: ast.lines().range(range, ColumnSettings::default()),
            selection_range: ast
                .lines()
                .range(selection_range, ColumnSettings::default()),
        })
    }
}
