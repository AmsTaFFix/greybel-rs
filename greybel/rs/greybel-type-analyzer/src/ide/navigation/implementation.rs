use greybel_core::{Ast, ColumnSettings, Position, Span};
use greybel_documents::Uri;
use rustc_hash::FxHashSet;

use super::Location;
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::Context;
use crate::model::{DocumentIndex, MapId, SlotId};

impl<'w> Analyzer<'w> {
    /// What extends a class or declared type, also indirectly; of a method, the overrides in its descendants.
    #[must_use]
    pub fn implementations(&self, uri: &Uri, position: Position) -> Vec<Location> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let mut locations = Vec::new();

        for (_, analysis, document) in self.entry_analyses(file) {
            locations.extend(self.implementations_in(analysis, document, ast, offset));
        }

        Self::sort_locations(locations)
    }

    fn implementations_in(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Vec<Location> {
        if let Some((node, slots)) =
            Context::new(ast, analysis, document, offset).referenced_slots()
        {
            let slots = Self::dispatch_slots(analysis, document, ast, node, slots);
            let overrides = analysis
                .model()
                .override_descendant_slots(analysis.types(), &slots);

            if !overrides.is_empty() {
                return self.member_locations(analysis, &overrides);
            }
        }

        let maps = Self::hierarchy_maps_at(analysis, document, ast, offset);

        if maps.is_empty() {
            return Vec::new();
        }

        let model = analysis.model();
        let types = analysis.types();
        let mut seen = FxHashSet::default();
        let mut locations = Vec::new();

        for map in maps {
            for descendant in model.descendant_maps(types, map) {
                if seen.insert(descendant)
                    && let Some(location) = self.map_location(analysis, descendant)
                {
                    locations.push(location);
                }
            }
        }

        locations
    }

    fn member_locations(self, analysis: &Analysis, slots: &[SlotId]) -> Vec<Location> {
        let references = analysis.references();
        let mut locations = Vec::new();

        for &slot in slots {
            for &site in references.definition_sites(slot) {
                if let Some((_, location)) = self.site_ast_location(analysis, site) {
                    locations.push(location);
                }
            }
        }

        locations
    }

    /// The location of a class's or declared type's own declaration.
    pub(crate) fn map_location(self, analysis: &Analysis, map: MapId) -> Option<Location> {
        let model = analysis.model();
        let (document, name, span) = if let Some(custom) = model.custom_type_of(map) {
            (custom.document, custom.name.as_str(), custom.span)
        } else {
            let id = model.class_declaration(map)?;
            let declaration = model.type_scope().get(id);

            (
                declaration.document,
                declaration.name.as_str(),
                declaration.span,
            )
        };

        self.document_location(analysis, document, name, span)
    }

    fn document_location(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        name: &str,
        span: Span,
    ) -> Option<Location> {
        let file = *analysis.documents().get(document as usize)?;
        let db = self.workspace().db();
        let ast = file.parse(db).ast()?;
        let span = Self::narrow_to_name(ast, span, name);

        Some(Location {
            uri: file.uri(db).clone(),
            range: ast.lines().range(span, ColumnSettings::default()),
        })
    }
}
