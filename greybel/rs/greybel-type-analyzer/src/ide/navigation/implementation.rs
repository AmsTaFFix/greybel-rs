use greybel_core::{Ast, ColumnSettings, Position, Span};
use greybel_documents::{SourceFile, Uri};

use super::Location;
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::annotation::type_name_at;
use crate::ide::{Context, SourceText};
use crate::model::{DocumentIndex, MapId, SlotId};

impl<'w> Analyzer<'w> {
    /// What extends a class or declared type, also indirectly; of a method, the overrides in its descendants. The
    /// same programs a search for the name at `position` reads: a class's or type's own search, then one for each
    /// descendant found, until none is new.
    #[must_use]
    pub fn implementations(&self, uri: &Uri, position: Position) -> Vec<Location> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        // A type name (`@type`/`@vtype`, `extends`, or a `type` statement) is never itself a class member, so a
        // slot-override search over it is both pointless and, for a type with no concrete backing declaration,
        // unbounded: `referenced_slots` then has no real site to anchor to and widens to the whole file.
        if type_name_at(ast, offset).is_none()
            && let Some(name) = SourceText::new(ast.source()).name_at(offset as usize)
        {
            let member_locations = self.member_implementations(file, ast, offset, name);

            if !member_locations.is_empty() {
                return Self::sort_locations(member_locations);
            }
        }

        let Some(analysis) = self.file_analysis(file) else {
            return Vec::new();
        };
        let Some(document) = analysis.document(file) else {
            return Vec::new();
        };

        Self::sort_locations(self.hierarchy_implementations(analysis, document, ast, offset))
    }

    /// A real reference resolves through `referenced_slots`; standing on the member's own name in a declared
    /// type's `@function`/`@property` block resolves through `member_declaration_at` instead, since that name is
    /// never itself a reference node — it is, as `define_type` builds it, the declared type's own entry for the
    /// member, found the same way an override already is.
    fn member_implementations(
        self,
        file: SourceFile,
        ast: &Ast,
        offset: u32,
        name: &str,
    ) -> Vec<Location> {
        let mut locations = Vec::new();

        for (analysis, document) in self.analyses_of(file, Some(name)) {
            let model = analysis.model();
            let slots: Vec<SlotId> = if let Some((node, slots)) =
                Context::new(ast, analysis, document, offset).referenced_slots()
            {
                Self::dispatch_slots(analysis, document, ast, node, slots)
            } else if let Some((slot, _)) = model.member_declaration_at(document, offset) {
                vec![slot]
            } else {
                continue;
            };
            let overrides = model.override_descendant_slots(analysis.types(), &slots);

            if !overrides.is_empty() {
                locations.extend(self.member_locations(analysis, &overrides));
            }
        }

        locations
    }

    /// The classes and declared types `hierarchy_maps_at` finds at this position, then every map that extends one
    /// of them, directly or through another map the same way: each round searches the programs that can name the
    /// maps the round before it found, so an indirect descendant is reached without analyzing every program.
    fn hierarchy_implementations(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Vec<Location> {
        let maps = Self::hierarchy_maps_at(analysis, document, ast, offset);
        let mut frontier: Vec<(SourceFile, String)> = maps
            .iter()
            .filter_map(|&map| Analyzer::declaring_name(analysis, map))
            .collect();
        let mut visited: Vec<(SourceFile, String)> = Vec::new();
        let mut locations = Vec::new();

        while let Some(current) = frontier.pop() {
            if visited.contains(&current) {
                continue;
            }

            let (declaring_file, name) = current.clone();

            visited.push(current);

            for (analysis, _, map) in self.named_hierarchy_maps(declaring_file, &name) {
                for descendant in analysis.model().direct_sub_maps(analysis.types(), map) {
                    if let Some(location) = self.map_location(analysis, descendant) {
                        locations.push(location);
                    }

                    if let Some(next) = Analyzer::declaring_name(analysis, descendant) {
                        frontier.push(next);
                    }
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
