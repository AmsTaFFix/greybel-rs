use greybel_core::ColumnSettings;
use meta_utils::BaseType;
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::{Context, Location};
use crate::model::{DocumentIndex, KeyRef, MapId, Site, SlotId};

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
        let (model, types) = (analysis.model(), analysis.types());
        let members = model.member_entries();
        let owners: Vec<MapId> = slots
            .iter()
            .filter_map(|slot| members.get(slot))
            .map(|&(map, _)| map)
            .collect();

        if owners.is_empty() {
            return None;
        }

        model.maps().find_map(|map| {
            let slot = model.map(map).own_entry(KeyRef::String(name))?;
            let chain = model.isa_chain(types, map);
            let is_related = owners.iter().any(|owner| {
                *owner == map
                    || chain.contains(owner)
                    || model.isa_chain(types, *owner).contains(&map)
            });

            if slots.contains(&slot) || !is_related {
                return None;
            }

            self.definition_conflict(analysis, slot)
        })
    }

    /// A variable that a use of the renamed one can see.
    fn find_variable_conflict(
        self,
        analysis: &Analysis,
        slots: &FxHashSet<SlotId>,
        name: &str,
    ) -> Option<NameConflict> {
        let db = self.workspace().db();
        let model = analysis.model();

        // Every name that occurs in the program has an ID.
        let name_id = model.name_id(name)?;
        let members = model.member_entries();
        let variables: Vec<SlotId> = slots
            .iter()
            .copied()
            .filter(|slot| !members.contains_key(slot))
            .collect();

        if variables.is_empty() {
            return None;
        }

        let conflict = model
            .has_variable(name_id)
            .then(|| analysis.references().find_reference_sites(&variables))
            .into_iter()
            .flatten()
            .find_map(|site| {
                let file = analysis.documents().get(site.document as usize)?;
                let ast = file.parse(db).ast()?;
                let scope =
                    Context::new(ast, analysis, site.document, ast.span(site.node).start).scope();
                let slot = model
                    .resolve_variable(scope, name)
                    .filter(|slot| !slots.contains(slot))?;

                self.definition_conflict(analysis, slot)
            });

        conflict.or_else(|| {
            self.calls_builtin(analysis, name)
                .then_some(NameConflict::Builtin)
        })
    }

    fn calls_builtin(self, analysis: &Analysis, name: &str) -> bool {
        let db = self.workspace().db();

        analysis
            .api()
            .member(BaseType::General.as_str(), name)
            .is_some()
            && analysis
                .documents()
                .iter()
                .enumerate()
                .any(|(index, file)| {
                    let (Ok(document), Some(ast)) =
                        (DocumentIndex::try_from(index), file.parse(db).ast())
                    else {
                        return false;
                    };

                    ast.nodes().iter().any(|(node, _)| {
                        ast.name(node) == Some(name)
                            && analysis
                                .references()
                                .slots(Site { document, node })
                                .is_empty()
                    })
                })
    }

    fn definition_conflict(self, analysis: &Analysis, slot: SlotId) -> Option<NameConflict> {
        let site = analysis
            .references()
            .definition_sites(slot)
            .iter()
            .copied()
            .find(|&site| !self.is_synthetic(analysis, site))?;
        let file = analysis.documents().get(site.document as usize)?;
        let db = self.workspace().db();
        let ast = file.parse(db).ast()?;

        Some(NameConflict::Definition(Location {
            uri: file.uri(db).clone(),
            range: ast
                .lines()
                .range(ast.span(site.node), ColumnSettings::default()),
        }))
    }
}
