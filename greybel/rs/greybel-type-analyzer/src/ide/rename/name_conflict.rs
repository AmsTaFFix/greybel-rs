use greybel_core::{ColumnSettings, NodeId, NodeKind};
use meta_utils::BaseType;
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::{Context, Location};
use crate::model::{DocumentIndex, KeyRef, MapId, MapOrigin, ScopeId, Site, SlotId};

/// What already has the new name where the renamed symbol is defined or used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameConflict {
    /// A built-in function that the program uses.
    Builtin,
    /// A variable or a member with its definition.
    Definition(Location),
}

impl NameConflict {
    /// Why a symbol can't be renamed to `name`.
    #[must_use]
    pub fn describe(&self, name: &str) -> String {
        match self {
            Self::Builtin => format!("Can't rename: \"{name}\" is a built-in function."),
            Self::Definition(location) => format!(
                "Can't rename: \"{name}\" is already defined at {}:{}.",
                location.uri.label(),
                location.range.start.line
            ),
        }
    }
}

impl Analyzer<'_> {
    pub(super) fn find_name_conflict(
        self,
        analysis: &Analysis,
        slots: &FxHashSet<SlotId>,
        name: &str,
    ) -> Option<NameConflict> {
        self.find_member_conflict(analysis, slots, name)
            .or_else(|| self.find_variable_conflict(analysis, slots, name))
    }

    /// A member of the same map, of one it inherits from or of one that inherits from it.
    fn find_member_conflict(
        self,
        analysis: &Analysis,
        slots: &FxHashSet<SlotId>,
        name: &str,
    ) -> Option<NameConflict> {
        let model = analysis.model();
        let owners: FxHashSet<MapId> = model
            .maps()
            .filter(|&map| {
                let map = model.map(map);

                !matches!(map.origin, MapOrigin::Scope(_))
                    && map.entries.values().any(|slot| slots.contains(slot))
            })
            .map(|map| Self::class_map(analysis, map))
            .collect();

        if owners.is_empty() {
            return None;
        }

        let ancestors: FxHashSet<MapId> = owners
            .iter()
            .flat_map(|&owner| Self::class_chain(analysis, owner))
            .collect();

        model.maps().find_map(|map| {
            let slot = model.map(map).own_entry(KeyRef::String(name))?;
            let class = Self::class_map(analysis, map);
            let is_related = ancestors.contains(&class)
                || Self::class_chain(analysis, class).any(|ancestor| owners.contains(&ancestor));

            if slots.contains(&slot) || !is_related {
                return None;
            }

            self.definition_conflict(analysis, slot)
        })
    }

    fn class_chain(analysis: &Analysis, map: MapId) -> impl Iterator<Item = MapId> + use<'_> {
        analysis
            .model()
            .isa_chain(analysis.types(), map)
            .into_iter()
            .map(|map| Self::class_map(analysis, map))
    }

    /// The map that declares a class or a type: the members that its methods set on `self` and those of a generic type
    /// with its arguments stand in maps of their own.
    fn class_map(analysis: &Analysis, mut map: MapId) -> MapId {
        let model = analysis.model();

        loop {
            map = match model.map(map).origin {
                MapOrigin::Instance(class) => class,
                MapOrigin::GenericInstance(id) => model.generic_instance(id).generic,
                _ => return map,
            };
        }
    }

    /// A variable or a built-in function that takes uses of the renamed variable, or whose uses it would take.
    fn find_variable_conflict(
        self,
        analysis: &Analysis,
        slots: &FxHashSet<SlotId>,
        name: &str,
    ) -> Option<NameConflict> {
        let model = analysis.model();

        // Every name that occurs in the program has an ID.
        model.name_id(name)?;

        let owners: Vec<(ScopeId, SlotId)> = std::iter::once(ScopeId::Global)
            .chain(model.functions().map(ScopeId::Function))
            .flat_map(|scope| {
                model
                    .variables(scope)
                    .filter(|(_, slot)| slots.contains(slot))
                    .map(move |(_, slot)| (scope, slot))
            })
            .collect();

        if owners.is_empty() {
            return None;
        }

        let conflict = owners.iter().find_map(|&(owner, _)| {
            let slot = model
                .variable(owner, name)
                .filter(|slot| !slots.contains(slot))?;

            self.definition_conflict(analysis, slot)
        });

        conflict.or_else(|| {
            self.variable_uses(analysis)
                .find_map(|(site, text, scope)| {
                    let used_slots = analysis.references().slots(site);
                    let is_new_name = text == name;

                    if !is_new_name && !used_slots.iter().any(|slot| slots.contains(slot)) {
                        return None;
                    }

                    let scopes: Vec<ScopeId> = model.visible_scopes(scope()).collect();

                    owners.iter().find_map(|&(owner, renamed)| {
                        let distance = scopes.iter().position(|&scope| scope == owner)?;
                        let shadowing = scopes[..distance]
                            .iter()
                            .find_map(|&scope| model.variable(scope, name));

                        if used_slots.contains(&renamed) {
                            return self.definition_conflict(analysis, shadowing?);
                        }

                        if !is_new_name || shadowing.is_some() {
                            return None;
                        }

                        match used_slots.first() {
                            Some(slot) if slots.contains(slot) => None,
                            Some(&slot) => self.definition_conflict(analysis, slot),
                            None => analysis
                                .api()
                                .member(BaseType::General.as_str(), name)
                                .map(|_| NameConflict::Builtin),
                        }
                    })
                })
        })
    }

    /// Every variable and built-in function that the code names, with its scope. `map.name` names neither, which
    /// includes `globals.name`.
    fn variable_uses<'a>(
        self,
        analysis: &'a Analysis,
    ) -> impl Iterator<Item = (Site, &'a str, impl Fn() -> ScopeId + 'a)> + 'a
    where
        Self: 'a,
    {
        let db = self.workspace().db();

        analysis
            .documents()
            .iter()
            .enumerate()
            .filter_map(move |(index, file)| {
                Some((DocumentIndex::try_from(index).ok()?, file.parse(db).ast()?))
            })
            .flat_map(move |(document, ast)| {
                let member_names: FxHashSet<NodeId> = ast
                    .nodes()
                    .iter()
                    .filter_map(|(_, node)| match &node.kind {
                        NodeKind::Member(member) => Some(member.identifier),
                        _ => None,
                    })
                    .collect();

                ast.nodes().iter().filter_map(move |(node, data)| {
                    let NodeKind::Identifier(identifier) = &data.kind else {
                        return None;
                    };
                    let offset = ast.span(node).start;
                    let scope = move || Context::new(ast, analysis, document, offset).scope();

                    (!member_names.contains(&node))
                        .then(|| (Site { document, node }, ast.resolve(identifier.name), scope))
                })
            })
    }

    fn definition_conflict(self, analysis: &Analysis, slot: SlotId) -> Option<NameConflict> {
        let db = self.workspace().db();
        let ast_of = |document: DocumentIndex| {
            let file = analysis.documents().get(document as usize)?;

            Some((file, file.parse(db).ast()?))
        };
        let site = analysis
            .references()
            .definition_sites(slot)
            .iter()
            .copied()
            .find(|&site| !self.is_synthetic(analysis, site));
        let (document, span) = match site {
            Some(site) => (site.document, ast_of(site.document)?.1.span(site.node)),
            // A member that only a type declares.
            None => *analysis.model().member_declarations(slot).first()?,
        };
        let (file, ast) = ast_of(document)?;

        Some(NameConflict::Definition(Location {
            uri: file.uri(db).clone(),
            range: ast.lines().range(span, ColumnSettings::default()),
        }))
    }
}
