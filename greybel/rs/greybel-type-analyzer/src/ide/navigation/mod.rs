mod group;
mod implementation;
mod links;
mod location;
mod reference_search;
mod type_definition;
mod unreachable;

use greybel_core::{Ast, ColumnSettings, LiteralValue, NodeId, NodeKind, Position, Range, Span};
use greybel_documents::{SourceFile, Uri};
pub use group::{BuiltinUse, GroupMember, MemberLink};
pub(crate) use links::ImportFlow;
use links::LinkTable;
pub use location::Location;
pub(crate) use reference_search::ReferenceSearch;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::analysis::Analysis;
use crate::analyzer::{Analyzer, TypedPlace};
use crate::annotation::{type_name_at, type_name_uses};
use crate::ide::Context;
use crate::member_access::MemberAccess;
use crate::model::{
    DocumentIndex, KeyRef, MapId, MapOrigin, SemanticModel, Site, SlotId, TypeName, TypeNameId,
    TypeNameKind,
};
use crate::types::{FunctionRef, Type, TypeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkScope {
    Group,
    Own,
}

#[derive(Debug, Default)]
pub(crate) struct ReferenceSet {
    pub(crate) locations: Vec<Location>,
    /// Uses through a computed key, as in `map[key]`: `references` lists them, `rename` doesn't edit them.
    pub(crate) computed_keys: Vec<Location>,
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

        let mut locations: Vec<Location> = self
            .analyses_at(file, ast, offset)
            .into_iter()
            .flat_map(|(analysis, document)| self.slot_definitions(analysis, document, ast, offset))
            .collect();

        if locations.is_empty() {
            locations = self
                .find_in_context(file, offset, TypedPlace::Receiver, |analysis, document| {
                    let locations = self.slot_definitions(analysis, document, ast, offset);

                    (!locations.is_empty()).then_some(locations)
                })
                .unwrap_or_default();
        }

        Self::sort_locations(locations)
    }

    fn slot_definitions(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Vec<Location> {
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

        self.locations(analysis, sites)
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

    /// The class or declared-type maps that a type name, or a value of that type, names at this position.
    pub(crate) fn hierarchy_maps_at(
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Vec<MapId> {
        if let Some(span) = type_name_at(ast, offset) {
            let scope = analysis.model().type_scope();

            if let Some(id) = scope.find(document, ast.slice(span)) {
                let declaration = scope.get(id);

                return match declaration.kind {
                    TypeNameKind::Custom => declaration.map.into_iter().collect(),
                    TypeNameKind::Class => declaration
                        .ty
                        .map(|ty| analysis.types().object_maps(ty).collect())
                        .unwrap_or_default(),
                    TypeNameKind::Alias | TypeNameKind::Enum => Vec::new(),
                };
            }
        }

        let model = analysis.model();
        let types = analysis.types();
        let Some(ty) = ast
            .path_at(offset)
            .into_iter()
            .rev()
            .find_map(|node| analysis.node_type(document, node))
        else {
            return Vec::new();
        };
        let mut maps = Vec::new();

        for variant in types.variants(ty) {
            let Type::Object(map) = types.get(variant) else {
                continue;
            };
            let declared = Self::declared_map(model, *map);
            let is_hierarchy_map = model.custom_type_of(declared).is_some()
                || model.class_declaration(declared).is_some();

            if is_hierarchy_map && !maps.contains(&declared) {
                maps.push(declared);
            }
        }

        maps
    }

    /// The file and name `map` is declared under, to search the programs that can reach a level of its hierarchy.
    pub(crate) fn declaring_name(
        analysis: &'w Analysis,
        map: MapId,
    ) -> Option<(SourceFile, String)> {
        let model = analysis.model();
        let (document, name) = if let Some(custom) = model.custom_type_of(map) {
            (custom.document, custom.name.clone())
        } else {
            let id = model.class_declaration(map)?;
            let declaration = model.type_scope().get(id);

            (declaration.document, declaration.name.clone())
        };
        let file = *analysis.documents().get(document as usize)?;

        Some((file, name))
    }

    /// The maps `name` names, in every program a search for it, starting from `file`, reads.
    pub(crate) fn named_hierarchy_maps(
        self,
        file: SourceFile,
        name: &str,
    ) -> Vec<(&'w Analysis, DocumentIndex, MapId)> {
        Self::collect_named_maps(self.analyses_of(file, Some(name)), name)
    }

    /// `named_hierarchy_maps`, but analyzing only the programs of files that name `name` right after `extends` or
    /// `new`: what `subtypes` needs, since the only place a direct subtype names its parent is such a position, and
    /// a bare-name search widens to nearly every file once the parent's name is a common word.
    pub(crate) fn extending_hierarchy_maps(
        self,
        file: SourceFile,
        name: &str,
    ) -> Vec<(&'w Analysis, DocumentIndex, MapId)> {
        Self::collect_named_maps(self.analyses_extending(file, name), name)
    }

    fn collect_named_maps(
        analyses: Vec<(&'w Analysis, DocumentIndex)>,
        name: &str,
    ) -> Vec<(&'w Analysis, DocumentIndex, MapId)> {
        analyses
            .into_iter()
            .flat_map(|(analysis, document)| {
                let scope = analysis.model().type_scope();
                let maps = scope.find(document, name).map_or_else(Vec::new, |id| {
                    let declaration = scope.get(id);

                    match declaration.kind {
                        TypeNameKind::Custom => declaration.map.into_iter().collect(),
                        TypeNameKind::Class => declaration
                            .ty
                            .map(|ty| analysis.types().object_maps(ty).collect())
                            .unwrap_or_default(),
                        TypeNameKind::Alias | TypeNameKind::Enum => Vec::new(),
                    }
                });

                maps.into_iter().map(move |map| (analysis, document, map))
            })
            .collect()
    }

    /// The span of `name`'s first occurrence inside `container`, or `container` if it isn't there.
    pub(crate) fn narrow_to_name(ast: &Ast, container: Span, name: &str) -> Span {
        let Some(slice) = ast
            .source()
            .get(container.start as usize..container.end as usize)
        else {
            return container;
        };
        let (Some(offset), Ok(length)) = (slice.find(name), u32::try_from(name.len())) else {
            return container;
        };
        let Ok(offset) = u32::try_from(offset) else {
            return container;
        };

        Span::new(container.start + offset, container.start + offset + length)
    }

    fn declared_map(model: &SemanticModel, map: MapId) -> MapId {
        match model.map(map).origin {
            MapOrigin::Instance(class) => Self::declared_map(model, class),
            MapOrigin::GenericInstance(id) => {
                Self::declared_map(model, model.generic_instance(id).generic)
            }
            _ => map,
        }
    }

    fn type_name_definitions(self, file: SourceFile, name: &str) -> Vec<Location> {
        let db = self.workspace().db();
        let mut locations = Vec::new();

        for (analysis, document) in self.root_documents(file, &self.entry_files(file)) {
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

        let origin_in = |analysis: &Analysis, document| {
            let (node, _) = Context::new(ast, analysis, document, offset).referenced_slots()?;

            Some(ast.lines().range(ast.span(node), ColumnSettings::default()))
        };

        self.analyses_at(file, ast, offset)
            .into_iter()
            .find_map(|(analysis, document)| origin_in(analysis, document))
            .or_else(|| self.find_in_context(file, offset, TypedPlace::Receiver, origin_in))
    }

    #[must_use]
    pub fn references(&self, uri: &Uri, position: Position) -> Vec<Location> {
        let mut set = self.reference_set(uri, position, ImportFlow::Value, LinkScope::Group);

        set.locations.append(&mut set.computed_keys);

        Self::sort_locations(set.locations)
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
        let Some((file, _, offset)) = self.locate(uri, position) else {
            return ReferenceSet::default();
        };

        ReferenceSearch::new(self, flow, scope).run(file, offset).0
    }

    fn member_names<'a>(analysis: &'a Analysis, slots: &[SlotId]) -> (FxHashSet<&'a str>, bool) {
        let names = Self::entry_names(analysis, slots);
        let is_method = names
            .keys()
            .all(|&slot| Self::is_function(analysis, analysis.model().slot_type(slot)));

        (names.into_values().collect(), is_method)
    }

    fn entry_names<'a>(analysis: &'a Analysis, slots: &[SlotId]) -> FxHashMap<SlotId, &'a str> {
        let slots: FxHashSet<SlotId> = slots.iter().copied().collect();

        analysis
            .model()
            .map_entries()
            .filter(|(_, slot)| slots.contains(slot))
            .filter_map(|(key, slot)| Some((slot, key.as_key_ref().as_str()?)))
            .collect()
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

            for (id, _) in ast.nodes().iter() {
                let Some(access) = MemberAccess::from_node(ast, id) else {
                    continue;
                };
                let span = MemberAccess::name_span(ast, access.key);
                let is_possible = !span.is_empty()
                    && access
                        .name_text(ast)
                        .is_some_and(|name| names.contains(&*name))
                    && analysis
                        .references()
                        .slots(Site {
                            document,
                            node: access.key,
                        })
                        .is_empty()
                    && !data_targets.contains(&id)
                    && !Self::is_user_function_call(analysis, document, ast, id)
                    && analysis
                        .node_type(document, access.base)
                        .is_some_and(|ty| Self::can_contain_member(analysis, ty, is_method));

                if is_possible {
                    sites.push((
                        (file, access.key),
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

    /// Member names passed in one call with their map, as in `replace(Log, "read", @fake)`: the function may use them as
    /// keys of the map.
    fn passed_name_sites(
        self,
        analysis: &Analysis,
        slots: &[SlotId],
        names: &FxHashSet<&str>,
    ) -> Vec<((SourceFile, NodeId), Location)> {
        if names.is_empty() {
            return Vec::new();
        }

        let db = self.workspace().db();
        let (model, types) = (analysis.model(), analysis.types());
        let mut sites = Vec::new();

        for (index, &file) in analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };

            for (_, node) in ast.nodes().iter() {
                let NodeKind::Call(call) = &node.kind else {
                    continue;
                };
                let arguments = ast.list(call.arguments);

                for &argument in arguments {
                    let NodeKind::Literal(literal) = ast.kind(argument) else {
                        continue;
                    };
                    let LiteralValue::String(text) = literal.value else {
                        continue;
                    };
                    let name = ast.read(text);
                    let has_map = names.contains(&*name)
                        && arguments
                            .iter()
                            .filter_map(|&other| analysis.node_type(document, other))
                            .flat_map(|ty| types.object_maps(ty))
                            .any(|map| {
                                model
                                    .visible_entry_slots(types, map, KeyRef::String(&name))
                                    .iter()
                                    .any(|slot| slots.contains(slot))
                            });

                    if has_map {
                        sites.push((
                            (file, argument),
                            Location {
                                uri: file.uri(db).clone(),
                                range: ast.lines().range(text.span(), ColumnSettings::default()),
                            },
                        ));
                    }
                }
            }
        }

        sites
    }

    fn can_contain_member(analysis: &Analysis, ty: TypeId, is_method: bool) -> bool {
        let types = analysis.types();

        // Only null is known of a parameter with the default null that no call passes: a caller out of sight passes the
        // rest, and a check for null leaves no type at all.
        if types.variants(ty).all(|variant| variant == TypeId::NULL) || ty == TypeId::NEVER {
            return true;
        }

        types.variants(ty).any(|variant| match types.get(variant) {
            Type::Unknown | Type::Any | Type::TypeParameter { .. } => true,
            Type::Map { value, .. } => !is_method || Self::can_be_function(analysis, *value),
            // A receiver that names a function is the value the function returns.
            Type::Function(function) => match Self::return_type(analysis, *function) {
                Some(value)
                    if !types
                        .variants(value)
                        .any(|ty| Self::is_function(analysis, ty)) =>
                {
                    Self::can_contain_member(analysis, value, is_method)
                }
                _ => false,
            },
            _ => false,
        })
    }

    /// `None` for functions of the game, whose types are known.
    fn return_type(analysis: &Analysis, function: FunctionRef) -> Option<TypeId> {
        let model = analysis.model();

        match function {
            FunctionRef::Any => Some(TypeId::ANY),
            FunctionRef::Body(id) => Some(model.slot_type(model.function(id).return_slot)),
            FunctionRef::Signature(id) => Some(model.declared_function(id).return_type),
            FunctionRef::Api(_) | FunctionRef::ApiMethod(_) => None,
        }
    }

    fn is_user_function_call(
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        node: NodeId,
    ) -> bool {
        let NodeKind::Call(call) = ast.kind(node) else {
            return false;
        };

        analysis
            .node_type(document, call.base)
            .is_some_and(|callee| {
                let mut functions = analysis.types().function_refs(callee).peekable();

                functions.peek().is_some()
                    && functions.all(|function| {
                        !matches!(function, FunctionRef::Api(_) | FunctionRef::ApiMethod(_))
                    })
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

    /// Names of classes and of types with a namesake variable resolve to its slots, and member names in a `type` to the
    /// member's.
    pub(crate) fn start_slots(
        self,
        analysis: &Analysis,
        document: DocumentIndex,
        ast: &Ast,
        offset: u32,
    ) -> Option<Vec<SlotId>> {
        if let Some(span) = type_name_at(ast, offset) {
            let scope = analysis.model().type_scope();
            let id = scope.find(document, ast.slice(span))?;

            return self.type_slots(analysis, id);
        }

        if let Some((slot, _)) = analysis.model().member_declaration_at(document, offset) {
            return Some(vec![slot]);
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

    fn type_slots(self, analysis: &Analysis, id: TypeNameId) -> Option<Vec<SlotId>> {
        let declaration = analysis.model().type_scope().get(id);

        match declaration.kind {
            TypeNameKind::Class => self.class_slots(analysis, id),
            TypeNameKind::Custom => self.namesake_slots(analysis, declaration),
            TypeNameKind::Alias | TypeNameKind::Enum => None,
        }
    }

    /// The slots of the top-level variable that has the name of `declaration` in the same file: the two are one thing to
    /// the reader, such as a module and the type that describes it.
    fn namesake_slots(self, analysis: &Analysis, declaration: &TypeName) -> Option<Vec<SlotId>> {
        let document = declaration.document;
        let file = analysis.documents().get(document as usize)?;
        let ast = file.parse(self.workspace().db()).ast()?;

        ast.body().iter().find_map(|&statement| {
            let NodeKind::Assignment(assignment) = ast.kind(statement) else {
                return None;
            };
            let node = assignment.variable;
            let is_namesake = matches!(ast.kind(node), NodeKind::Identifier(_))
                && ast.name(node) == Some(declaration.name.as_str());

            is_namesake.then(|| {
                analysis
                    .references()
                    .slots(Site { document, node })
                    .to_vec()
            })
        })
    }

    fn class_name_locations(self, analysis: &Analysis, slots: &[SlotId]) -> Vec<Location> {
        let db = self.workspace().db();
        let scope = analysis.model().type_scope();
        let mut locations = Vec::new();

        for (id, declaration) in scope.iter() {
            let named_slots = self.type_slots(analysis, id);

            if !named_slots.is_some_and(|named| named.iter().any(|slot| slots.contains(slot))) {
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

    fn member_declaration_locations(
        self,
        analysis: &Analysis,
        slots: &[SlotId],
    ) -> Vec<(SourceFile, Span, Location)> {
        let db = self.workspace().db();

        slots
            .iter()
            .flat_map(|&slot| analysis.model().member_declarations(slot))
            .filter_map(|&(document, span)| {
                let file = *analysis.documents().get(document as usize)?;
                let ast = file.parse(db).ast()?;
                let location = Location {
                    uri: file.uri(db).clone(),
                    range: ast.lines().range(span, ColumnSettings::default()),
                };

                Some((file, span, location))
            })
            .collect()
    }

    pub(crate) fn is_synthetic(self, analysis: &Analysis, site: Site) -> bool {
        analysis.is_synthetic(self.workspace().db(), site)
    }

    pub(crate) fn locations(self, analysis: &Analysis, sites: Vec<Site>) -> Vec<Location> {
        let db = self.workspace().db();

        sites
            .into_iter()
            .filter_map(|site| {
                let file = *analysis.documents().get(site.document as usize)?;
                let ast = file.parse(db).ast()?;

                Some(Location {
                    uri: file.uri(db).clone(),
                    range: ast.lines().range(
                        MemberAccess::name_span(ast, site.node),
                        ColumnSettings::default(),
                    ),
                })
            })
            .collect()
    }
}
