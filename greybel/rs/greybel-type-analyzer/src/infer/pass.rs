use std::mem;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::flow::{SideEffect, SideEffectTable};
use super::validation::DeferredDiagnostic;
use crate::diagnostic::Diagnostic;
use crate::model::{CallContextId, DocumentIndex, GenericInstanceId, Site, SlotId};
use crate::types::TypeId;

#[derive(Default)]
pub(crate) struct Pass {
    pub index: usize,
    pub has_changes: bool,
    pub diagnostics: Vec<(DocumentIndex, Diagnostic)>,
    pub deferred_diagnostics: Vec<DeferredDiagnostic>,
    pub function_side_effects: SideEffectTable,
    pub document_side_effects: FxHashMap<DocumentIndex, Rc<SideEffect>>,
    pub visits: PassVisitTable,
    /// `(value, target)` type pairs used to link `type` member slots after inference.
    pub conformances: FxHashSet<(TypeId, TypeId)>,
    pub container_targets: FxHashSet<ContainerUse>,
    pub container_mutations: FxHashSet<ContainerUse>,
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
    pub generic_instances: FxHashSet<GenericInstanceId>,
    pub invalid_operations: FxHashSet<Site>,
}

#[derive(Default)]
pub(crate) struct PreviousPass {
    pub function_side_effects: SideEffectTable,
}

impl Pass {
    pub(crate) fn new(index: usize) -> Self {
        let mut pass = Self {
            index,
            ..Self::default()
        };

        pass.visits.documents.insert(0);

        pass
    }

    pub(crate) fn report_counts(&self) -> (usize, usize) {
        (self.diagnostics.len(), self.deferred_diagnostics.len())
    }

    pub(crate) fn truncate_reports(&mut self, counts: (usize, usize)) {
        self.diagnostics.truncate(counts.0);
        self.deferred_diagnostics.truncate(counts.1);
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
