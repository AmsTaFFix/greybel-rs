mod types;

use greybel_core::{ColumnSettings, Position};
use greybel_documents::Uri;
pub use types::TypeHierarchyItem;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::SymbolKind;
use crate::model::{MapId, SemanticModel};
use crate::types::TypeTable;

impl<'w> Analyzer<'w> {
    /// The classes and declared types at this position, to start browsing their hierarchy from.
    #[must_use]
    pub fn prepare_type_hierarchy(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let mut items = Vec::new();

        for (_, analysis, document) in self.entry_analyses(file) {
            for map in Self::hierarchy_maps_at(analysis, document, ast, offset) {
                if let Some(item) = self.hierarchy_item(analysis, map)
                    && !items.contains(&item)
                {
                    items.push(item);
                }
            }
        }

        items
    }

    /// The base class, or `@extends` type, this item names directly.
    #[must_use]
    pub fn supertypes(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        self.related_types(uri, position, SemanticModel::direct_super_maps)
    }

    /// The classes and declared types that directly extend this item.
    #[must_use]
    pub fn subtypes(&self, uri: &Uri, position: Position) -> Vec<TypeHierarchyItem> {
        self.related_types(uri, position, SemanticModel::direct_sub_maps)
    }

    fn related_types(
        self,
        uri: &Uri,
        position: Position,
        related: fn(&SemanticModel, &TypeTable, MapId) -> Vec<MapId>,
    ) -> Vec<TypeHierarchyItem> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let mut items = Vec::new();

        for (_, analysis, document) in self.entry_analyses(file) {
            let model = analysis.model();
            let types = analysis.types();

            for map in Self::hierarchy_maps_at(analysis, document, ast, offset) {
                for related_map in related(model, types, map) {
                    if let Some(item) = self.hierarchy_item(analysis, related_map)
                        && !items.contains(&item)
                    {
                        items.push(item);
                    }
                }
            }
        }

        items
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
