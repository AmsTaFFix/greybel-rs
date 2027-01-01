use std::mem;
use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::flow::{SideEffect, SideEffectTable};
use super::validation::DeferredDiagnostic;
use crate::diagnostic::Diagnostic;
use crate::model::{CallContextId, DocumentIndex, FunctionId, GenericInstanceId, Site, SlotId};
use crate::types::TypeId;

#[derive(Default)]
pub(crate) struct Pass {
    pub index: usize,
    pub has_changes: bool,
    pub findings: Findings,
    pub function_side_effects: SideEffectTable,
    pub document_side_effects: FxHashMap<DocumentIndex, Arc<SideEffect>>,
    pub visits: PassVisitTable,
}

/// The function that the current code belongs to: one directly below the top level of a file or a call context with all
/// functions in it, or the top level of a module. `None` is the top level of the program.
pub(crate) type Unit = Option<FunctionId>;

/// What inference finds out other than types.
#[derive(Clone, Default)]
pub(crate) struct Findings {
    pub reports: Vec<Report>,
    pub deferred_diagnostics: Vec<DeferredDiagnostic>,
    /// `(value, target)` type pairs used to link `type` member slots after inference.
    pub conformances: FxHashSet<(Unit, (TypeId, TypeId))>,
    pub container_targets: FxHashSet<(Unit, ContainerUse)>,
    pub container_mutations: FxHashSet<(Unit, ContainerUse)>,
}

impl Findings {
    /// Takes the findings of `units` from `other`, which has no others.
    pub(crate) fn replace_units(&mut self, units: &FxHashSet<Unit>, other: Self) {
        self.reports.retain(|report| !units.contains(&report.unit));
        self.deferred_diagnostics
            .retain(|diagnostic| !units.contains(&diagnostic.unit()));
        self.conformances.retain(|(unit, _)| !units.contains(unit));
        self.container_targets
            .retain(|(unit, _)| !units.contains(unit));
        self.container_mutations
            .retain(|(unit, _)| !units.contains(unit));
        self.extend(other);
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.reports.extend(other.reports);
        self.deferred_diagnostics.extend(other.deferred_diagnostics);
        self.conformances.extend(other.conformances);
        self.container_targets.extend(other.container_targets);
        self.container_mutations.extend(other.container_mutations);
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Report {
    pub document: DocumentIndex,
    pub unit: Unit,
    pub diagnostic: Diagnostic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ContainerUse {
    pub slot: SlotId,
    pub container_type: TypeId,
    /// `slot` is a direct variable of the scope where the use was recorded.
    pub is_local: bool,
}

#[derive(Default)]
pub(crate) struct PassVisitTable {
    pub documents: FxHashSet<DocumentIndex>,
    pub contexts: FxHashSet<CallContextId>,
    /// Those that ran, and how many changes `SemanticModel` had logged when they started.
    pub units: FxHashMap<Unit, usize>,
    /// Those with a loop that needs another pass.
    pub unstable_units: FxHashSet<Unit>,
    pub generic_instances: FxHashSet<GenericInstanceId>,
    pub invalid_operations: FxHashSet<Site>,
}

#[derive(Default)]
pub(crate) struct PreviousPass {
    pub function_side_effects: SideEffectTable,
}

impl Pass {
    pub(crate) fn new(index: usize, previous: &PreviousPass) -> Self {
        Self {
            index,
            function_side_effects: previous.function_side_effects.next_pass(),
            ..Self::default()
        }
    }

    pub(crate) fn report_counts(&self) -> (usize, usize) {
        let findings = &self.findings;

        (findings.reports.len(), findings.deferred_diagnostics.len())
    }

    pub(crate) fn truncate_reports(&mut self, counts: (usize, usize)) {
        self.findings.reports.truncate(counts.0);
        self.findings.deferred_diagnostics.truncate(counts.1);
    }

    pub(crate) fn finish_side_effects(&mut self, previous: &mut PreviousPass) {
        if !self
            .function_side_effects
            .has_same_variables(&previous.function_side_effects)
        {
            self.has_changes = true;
        }

        previous.function_side_effects = mem::take(&mut self.function_side_effects);
        previous.function_side_effects.close_member_writes();
    }
}
