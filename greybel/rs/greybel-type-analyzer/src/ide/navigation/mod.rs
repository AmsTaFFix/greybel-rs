mod group;
mod links;
mod location;
mod type_definition;
mod unreachable;

use greybel_core::{Ast, ColumnSettings, NodeId, NodeKind, Position, Range};
use greybel_documents::{SourceFile, Uri};
use group::SlotLink;
pub use group::{BuiltinUse, GroupMember, MemberLink};
pub(crate) use links::ImportFlow;
pub use location::Location;
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::annotation::{type_name_at, type_name_uses};
use crate::ide::Context;
use crate::model::{DocumentIndex, MapId, MapOrigin, Site, SlotId, TypeNameId, TypeNameKind};
use crate::types::{Type, TypeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkScope {
    Group,
    Own,
}

#[derive(Debug, Default)]
pub(crate) struct ReferenceSet {
    pub(crate) locations: Vec<Location>,
    pub(crate) group: Vec<GroupMember>,
    pub(crate) builtin_uses: Vec<BuiltinUse>,
    pub(crate) sites: FxHashSet<(SourceFile, NodeId)>,
    pub(crate) possible_references: Vec<((SourceFile, NodeId), Location)>,
}

impl ReferenceSet {
    fn finish(&mut self, own_definitions: &[Location]) {
        let sites = &self.sites;

        self.possible_references
            .retain(|(site, _)| !sites.contains(site));
        self.group
            .retain(|member| !own_definitions.contains(&member.location));
        self.group.sort_by(|a, b| {
            (&a.location.uri, a.location.range.start)
                .cmp(&(&b.location.uri, b.location.range.start))
        });
        self.group.dedup_by(|a, b| a.location == b.location);
        self.builtin_uses.sort_by(|a, b| {
            (&a.location.uri, a.location.range.start)
                .cmp(&(&b.location.uri, b.location.range.start))
        });
        self.builtin_uses.dedup_by(|a, b| a.location == b.location);
    }
}

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn definition(&self, uri: &Uri, position: Position) -> Vec<Location> {
        if let Some(location) = self.import_definition(uri, position) {
            return vec![location];
        }

        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        if let Some(span) = type_name_at(ast, offset) {
            return self.type_name_definitions(file, ast.slice(span));
        }

        let mut locations = Vec::new();

        for (analysis, document) in self.analyses_of(file) {
            let context = Context::new(ast, analysis, document, offset);
            let slots = match context.referenced_slots() {
                Some((node, slots)) => Self::dispatch_slots(analysis, document, ast, node, slots),
                None => context.singleton_entry_slots(),
            };
            let references = analysis.references();
            let sites = slots
                .iter()
                .flat_map(|&slot| references.definition_sites(slot).iter().copied())
                .collect();

            locations.extend(self.locations(analysis, sites));
        }

        Self::sort_locations(locations)
    }

    pub(crate) fn dispatch_slots(
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        node: NodeId,
        slots: &[SlotId],
    ) -> Vec<SlotId> {
        let mut slots = slots.to_vec();
        let references = analysis.references();
        let site = Site { document, node };
        let is_definition = slots
            .iter()
            .any(|&slot| references.definition_sites(slot).contains(&site));
        let member = ast
            .path_at(ast.span(node).start)
            .into_iter()
            .find_map(|candidate| match ast.kind(candidate) {
                NodeKind::Member(member) if candidate == node || member.identifier == node => {
                    Some(member)
                }
                _ => None,
            });
        let (false, Some(member)) = (is_definition, member) else {
            return slots;
        };
        let (Some(key), Some(receiver)) = (
            ast.text(member.identifier),
            analysis.node_type(document, member.base),
        ) else {
            return slots;
        };
        let receivers: Vec<MapId> = analysis.types().object_maps(receiver).collect();

        for slot in analysis
            .model()
            .subclass_slots(analysis.types(), &receivers, key)
        {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }

        slots
    }

    fn type_name_definitions(self, file: SourceFile, name: &str) -> Vec<Location> {
        let db = self.workspace().db();
        let mut locations = Vec::new();

        for (_, analysis, document) in self.entry_analyses(file) {
            let scope = analysis.model().type_scope();
            let Some(id) = scope.find(document, name) else {
                continue;
            };
            let declaration = scope.get(id);
            let Some(target) = analysis.documents().get(declaration.document as usize) else {
                continue;
            };
            let Some(target_ast) = target.parse(db).ast() else {
                continue;
            };

            locations.push(Location {
                uri: target.uri(db).clone(),
                range: target_ast
                    .lines()
                    .range(declaration.span, ColumnSettings::default()),
            });
        }

        Self::sort_locations(locations)
    }

    #[must_use]
    pub fn definition_origin(&self, uri: &Uri, position: Position) -> Option<Range> {
        if let Some(range) = self.import_path_range(uri, position) {
            return Some(range);
        }

        let (file, ast, offset) = self.locate(uri, position)?;

        self.analyses_of(file)
            .into_iter()
            .find_map(|(analysis, document)| {
                let (node, _) = Context::new(ast, analysis, document, offset).referenced_slots()?;

                Some(ast.lines().range(ast.span(node), ColumnSettings::default()))
            })
    }

    #[must_use]
    pub fn references(&self, uri: &Uri, position: Position) -> Vec<Location> {
        Self::sort_locations(
            self.reference_set(uri, position, ImportFlow::Value, LinkScope::Group)
                .locations,
        )
    }

    #[must_use]
    pub fn group_members(&self, uri: &Uri, position: Position) -> Vec<GroupMember> {
        self.reference_set(uri, position, ImportFlow::Value, LinkScope::Group)
            .group
    }

    #[must_use]
    pub fn builtin_uses(&self, uri: &Uri, position: Position) -> Vec<BuiltinUse> {
        self.reference_set(uri, position, ImportFlow::Value, LinkScope::Group)
            .builtin_uses
    }

    /// Member-name uses on receivers of unknown type, omitted by `references`.
    #[must_use]
    pub fn possible_references(&self, uri: &Uri, position: Position) -> Vec<Location> {
        let set = self.reference_set(uri, position, ImportFlow::Value, LinkScope::Group);

        Self::sort_locations(
            set.possible_references
                .into_iter()
                .map(|(_, location)| location)
                .collect(),
        )
    }

    pub(crate) fn reference_set(
        self,
        uri: &Uri,
        position: Position,
        flow: ImportFlow,
        scope: LinkScope,
    ) -> ReferenceSet {
        let mut set = ReferenceSet::default();
        let Some((file, _, offset)) = self.locate(uri, position) else {
            return set;
        };
        let db = self.workspace().db();
        let mut places = vec![(file, offset)];
        let mut analyses: Vec<&Analysis> = Vec::new();
        let mut own_definitions: Vec<Location> = Vec::new();
        let mut member_names: FxHashSet<&str> = FxHashSet::default();
        let mut is_member_method = true;
        let mut known_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut next = 0;

        while let Some(&(file, offset)) = places.get(next) {
            next += 1;

            let Some(ast) = file.parse(db).ast() else {
                continue;
            };

            for (analysis, document) in self.analyses_of(file) {
                if analyses
                    .iter()
                    .any(|&previous| std::ptr::eq(previous, analysis))
                {
                    continue;
                }

                let Some(slots) = self.start_slots(analysis, document, ast, offset) else {
                    continue;
                };

                analyses.push(analysis);

                let group = match scope {
                    LinkScope::Group => {
                        let start = Context::new(ast, analysis, document, offset)
                            .referenced_slots()
                            .map(|(node, _)| Site { document, node });

                        self.group_slots(analysis, &slots, start)
                    }
                    LinkScope::Own => slots.iter().map(|&slot| (slot, SlotLink::Start)).collect(),
                };

                if analyses.len() == 1 {
                    let references = analysis.references();
                    let own = group
                        .iter()
                        .filter(|&&(_, link)| link == SlotLink::Start)
                        .flat_map(|&(slot, _)| references.definition_sites(slot).iter().copied())
                        .collect();

                    own_definitions = self.locations(analysis, own);
                }

                set.group
                    .extend(self.collect_group_members(analysis, &group));

                if scope == LinkScope::Group {
                    set.builtin_uses
                        .extend(self.find_builtin_uses(analysis, &group));
                }

                let slots = group.into_iter().map(|(slot, _)| slot).collect();
                let slots = self.link_slots(analysis, slots, flow);
                let references = analysis.references();
                let sites: Vec<Site> = references
                    .find_reference_sites(&slots)
                    .filter(|&site| !self.is_synthetic(analysis, site))
                    .collect();

                set.sites.extend(sites.iter().filter_map(|site| {
                    Some((
                        *analysis.documents().get(site.document as usize)?,
                        site.node,
                    ))
                }));
                set.locations.extend(self.locations(analysis, sites));
                set.locations
                    .extend(self.class_name_locations(analysis, &slots));

                let (names, is_method) = Self::member_names(analysis, &slots);

                set.possible_references
                    .extend(self.possible_sites(analysis, &names, is_method));
                member_names.extend(names);
                is_member_method &= is_method;
                known_files.extend(analysis.documents().iter().copied());

                let definitions = slots
                    .iter()
                    .flat_map(|&slot| references.definition_sites(slot).iter().copied());

                for place in definitions.filter_map(|site| self.site_location(analysis, site)) {
                    if !places.contains(&place) {
                        places.push(place);
                    }
                }
            }
        }

        for analysis in self.unreachable_analyses(&known_files, &member_names) {
            set.possible_references.extend(self.possible_sites(
                analysis,
                &member_names,
                is_member_method,
            ));
        }

        set.finish(&own_definitions);

        set
    }

    fn member_names<'a>(analysis: &'a Analysis, slots: &[SlotId]) -> (FxHashSet<&'a str>, bool) {
        let model = analysis.model();
        let mut names = FxHashSet::default();
        let mut is_method = true;
        let entries = model
            .maps()
            .map(|map| model.map(map))
            .filter(|map| !matches!(map.origin, MapOrigin::Scope(_)))
            .flat_map(|map| map.entries.iter())
            .filter(|(_, slot)| slots.contains(slot));

        for (key, &slot) in entries {
            if let Some(name) = key.as_key_ref().as_str() {
                names.insert(name);
                is_method &= Self::is_function(analysis, model.slot_type(slot));
            }
        }

        (names, is_method)
    }

    fn possible_sites(
        self,
        analysis: &Analysis,
        names: &FxHashSet<&str>,
        is_method: bool,
    ) -> Vec<((SourceFile, NodeId), Location)> {
        if names.is_empty() {
            return Vec::new();
        }

        let db = self.workspace().db();
        let mut sites = Vec::new();

        for (index, &file) in analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };
            let data_targets = if is_method {
                Self::find_data_targets(analysis, document, ast)
            } else {
                FxHashSet::default()
            };

            for (id, node) in ast.nodes().iter() {
                let NodeKind::Member(member) = &node.kind else {
                    continue;
                };
                let span = ast.span(member.identifier);
                let is_possible = !span.is_empty()
                    && ast
                        .text(member.identifier)
                        .is_some_and(|name| names.contains(name))
                    && analysis
                        .references()
                        .slots(Site {
                            document,
                            node: member.identifier,
                        })
                        .is_empty()
                    && !data_targets.contains(&id)
                    && analysis
                        .node_type(document, member.base)
                        .is_some_and(|ty| Self::can_contain_member(analysis, ty, is_method));

                if is_possible {
                    sites.push((
                        (file, member.identifier),
                        Location {
                            uri: file.uri(db).clone(),
                            range: ast.lines().range(span, ColumnSettings::default()),
                        },
                    ));
                }
            }
        }

        sites
    }

    fn can_contain_member(analysis: &Analysis, ty: TypeId, is_method: bool) -> bool {
        let types = analysis.types();

        types.variants(ty).any(|variant| match types.get(variant) {
            Type::Unknown | Type::Any | Type::TypeParameter { .. } => true,
            Type::Map { value, .. } => !is_method || Self::can_be_function(analysis, *value),
            _ => false,
        })
    }

    /// Operator results are never functions.
    fn find_data_targets(
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
    ) -> FxHashSet<NodeId> {
        ast.nodes()
            .iter()
            .filter_map(|(_, node)| {
                let NodeKind::Assignment(assignment) = &node.kind else {
                    return None;
                };
                let is_operation = matches!(
                    ast.kind(assignment.init),
                    NodeKind::Binary(_)
                        | NodeKind::Logical(_)
                        | NodeKind::ComparisonGroup(_)
                        | NodeKind::Bitwise(_)
                );
                let can_be_function = !is_operation
                    && analysis
                        .node_type(document, assignment.init)
                        .is_none_or(|ty| Self::can_be_function(analysis, ty));

                (!can_be_function).then_some(assignment.variable)
            })
            .collect()
    }

    fn can_be_function(analysis: &Analysis, ty: TypeId) -> bool {
        let types = analysis.types();

        types.variants(ty).any(|variant| {
            matches!(
                types.get(variant),
                Type::Unknown | Type::Any | Type::TypeParameter { .. } | Type::Function(_)
            )
        })
    }

    fn is_function(analysis: &Analysis, ty: TypeId) -> bool {
        let types = analysis.types();
        let mut variants = types.variants(ty).peekable();

        variants.peek().is_some()
            && variants.all(|variant| matches!(types.get(variant), Type::Function(_)))
    }

    /// Class names in type annotations resolve to the class's slots.
    pub(crate) fn start_slots(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Option<Vec<SlotId>> {
        if let Some(span) = type_name_at(ast, offset) {
            let scope = analysis.model().type_scope();
            let id = scope.find_kind(document, ast.slice(span), TypeNameKind::Class)?;

            return self.class_slots(analysis, id);
        }

        Context::new(ast, analysis, document, offset)
            .referenced_slots()
            .map(|(_, slots)| slots.to_vec())
    }

    fn class_slots(self, analysis: &Analysis, id: TypeNameId) -> Option<Vec<SlotId>> {
        let declaration = analysis.model().type_scope().get(id);
        let file = analysis.documents().get(declaration.document as usize)?;
        let ast = file.parse(self.workspace().db()).ast()?;
        let context = Context::new(ast, analysis, declaration.document, declaration.span.start);

        context.referenced_slots().map(|(_, slots)| slots.to_vec())
    }

    fn class_name_locations(self, analysis: &Analysis, slots: &[SlotId]) -> Vec<Location> {
        let db = self.workspace().db();
        let scope = analysis.model().type_scope();
        let mut locations = Vec::new();

        for (id, declaration) in scope.iter() {
            let is_class_reference = declaration.kind == TypeNameKind::Class
                && self
                    .class_slots(analysis, id)
                    .is_some_and(|class| class.iter().any(|slot| slots.contains(slot)));

            if !is_class_reference {
                continue;
            }

            for (index, file) in analysis.documents().iter().enumerate() {
                let (Ok(viewer), Some(ast)) =
                    (DocumentIndex::try_from(index), file.parse(db).ast())
                else {
                    continue;
                };

                if scope.find(viewer, &declaration.name) != Some(id) {
                    continue;
                }

                locations.extend(
                    type_name_uses(ast, &declaration.name)
                        .into_iter()
                        .map(|span| Location {
                            uri: file.uri(db).clone(),
                            range: ast.lines().range(span, ColumnSettings::default()),
                        }),
                );
            }
        }

        locations
    }

    pub(crate) fn is_synthetic(self, analysis: &Analysis, site: Site) -> bool {
        analysis
            .documents()
            .get(site.document as usize)
            .and_then(|file| file.parse(self.workspace().db()).ast())
            .is_some_and(|ast| ast.span(site.node).is_empty())
    }

    fn site_location(self, analysis: &Analysis, site: Site) -> Option<(SourceFile, u32)> {
        let file = *analysis.documents().get(site.document as usize)?;
        let ast = file.parse(self.workspace().db()).ast()?;

        Some((file, ast.span(site.node).start))
    }

    fn locations(self, analysis: &Analysis, sites: Vec<Site>) -> Vec<Location> {
        let db = self.workspace().db();

        sites
            .into_iter()
            .filter_map(|site| {
                let file = *analysis.documents().get(site.document as usize)?;
                let ast = file.parse(db).ast()?;

                Some(Location {
                    uri: file.uri(db).clone(),
                    range: ast
                        .lines()
                        .range(ast.span(site.node), ColumnSettings::default()),
                })
            })
            .collect()
    }
}
