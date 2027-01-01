use std::mem;

use greybel_core::NodeKind;
use rustc_hash::FxHashMap;

use super::access_path::AccessPathTable;
use super::side_effect::SideEffectFrame;
use super::{Fact, FactTable, FlowState, GuardTable};
use crate::infer::Program;
use crate::infer::context::{Binding, BindingSet, BindingUse};
use crate::layer::LayeredMap;
use crate::model::{CallContextId, Dependency, FunctionId, ScopeId, SemanticModel, Site, SlotId};
use crate::types::TypeTable;

pub(crate) type LoopKey = (Site, Option<CallContextId>);

#[derive(Default)]
pub(crate) struct Tracker {
    pub state: FlowState,
    pub(super) access_paths: AccessPathTable,
    loop_stack: Vec<LoopFrame>,
    pub(super) side_effect_stack: Vec<SideEffectFrame>,
    binding_use: FxHashMap<Site, BindingUse>,
    binding_changes: LayeredMap<FunctionId, Vec<(Binding, SlotId)>>,
    pub(super) own_slots: FxHashMap<FunctionId, Vec<SlotId>>,
    indirect_additions: LayeredMap<Site, BindingSet>,
    loop_back_states: FxHashMap<LoopKey, FlowState>,
    pub guards: GuardTable,
}

pub(crate) struct OuterBody {
    state: FlowState,
    loops: Vec<LoopFrame>,
}

pub(crate) struct LoopFrame {
    pub break_states: Vec<FlowState>,
    pub continue_states: Vec<FlowState>,
}

impl Tracker {
    /// What the functions of files that later programs share do to their arguments.
    pub(crate) fn into_shared(mut self) -> Self {
        self.binding_changes.share();
        self.indirect_additions.share();

        self.copy_shared()
    }

    pub(crate) fn copy_shared(&self) -> Self {
        Self {
            binding_changes: self.binding_changes.clone(),
            indirect_additions: self.indirect_additions.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn enter_body(&mut self) -> OuterBody {
        OuterBody {
            state: mem::take(&mut self.state),
            loops: mem::take(&mut self.loop_stack),
        }
    }

    pub(crate) fn exit_body(&mut self, outer: OuterBody) {
        self.state = outer.state;
        self.loop_stack = outer.loops;
    }

    pub(crate) fn enter_loop(&mut self) {
        self.loop_stack.push(LoopFrame {
            break_states: Vec::new(),
            continue_states: Vec::new(),
        });
    }

    pub(crate) fn exit_loop(&mut self) -> LoopFrame {
        self.loop_stack.pop().expect("entered the loop")
    }

    pub(crate) fn exit_iteration(&mut self, is_break: bool) {
        let state = mem::replace(&mut self.state, FlowState::unreachable());

        if let Some(frame) = self.loop_stack.last_mut() {
            if is_break {
                frame.break_states.push(state);
            } else {
                frame.continue_states.push(state);
            }
        }
    }

    pub(crate) fn loop_back_state(&self, key: &LoopKey) -> Option<&FlowState> {
        self.loop_back_states.get(key)
    }

    pub(crate) fn insert_loop_back_state(&mut self, key: LoopKey, state: FlowState) {
        self.loop_back_states.insert(key, state);
    }

    pub(crate) fn unassign_variables(
        &mut self,
        model: &SemanticModel,
        scope: ScopeId,
        bound_slots: &[SlotId],
    ) {
        for (_, slot) in model.variables(scope) {
            if !bound_slots.contains(&slot) {
                self.state.facts.insert(slot, Fact::NO_ASSIGNMENT);
            }
        }
    }

    pub(crate) fn refine(&mut self, types: &mut TypeTable, facts: &FactTable) {
        let mut state = mem::take(&mut self.state);

        self.refine_state(types, &mut state, facts);
        self.state = state;
    }

    pub(crate) fn clone_with_facts(
        &mut self,
        types: &mut TypeTable,
        state: &FlowState,
        facts: &FactTable,
    ) -> FlowState {
        let mut state = state.clone();

        self.refine_state(types, &mut state, facts);

        state
    }

    fn refine_state(&mut self, types: &mut TypeTable, state: &mut FlowState, facts: &FactTable) {
        let default_fact = state.default_fact();

        for (path, restriction) in facts.iter() {
            let fact = match path.variable_slot() {
                Some(slot) => state.facts.get_or_insert(slot, default_fact),
                None => {
                    let id = self.access_paths.insert(path.clone());

                    state.members.get_or_insert(id, path)
                }
            };

            fact.kinds &= restriction.kinds;
            fact.isa = fact.isa.and(restriction.isa);
            fact.literal = fact.literal.and(restriction.literal, types);
            fact.type_name = fact.type_name.and(restriction.type_name, types);
            fact.typeof_name = fact.typeof_name.and(restriction.typeof_name, types);
        }
    }

    pub(crate) fn binding_use(
        &mut self,
        program: &Program<'_>,
        model: &SemanticModel,
        function: FunctionId,
    ) -> BindingUse {
        let data = model.function(function);

        if let Some(&uses) = self.binding_use.get(&data.site) {
            return uses;
        }

        let ast = program.ast(data.site.document);
        let uses = match ast.kind(data.site.node) {
            NodeKind::Function(declaration) => BindingUse::search(
                ast,
                program.api,
                &data.parameters,
                ast.list(declaration.body),
            ),
            // Imported module top levels run as functions; calls may change any of their variables.
            _ => BindingUse {
                has_scope_access: true,
                ..BindingUse::default()
            },
        };

        self.binding_use.insert(data.site, uses);

        uses
    }

    pub(crate) fn additions(
        &self,
        model: &SemanticModel,
        function: FunctionId,
        uses: BindingUse,
    ) -> BindingSet {
        let site = model.function(function).site;
        let mut additions = uses.additions;

        if let Some(&indirect) = self.indirect_additions.get(&site) {
            additions.extend(indirect);
        }

        additions
    }

    pub(crate) fn add_indirect_addition(&mut self, site: Site, binding: Binding) -> bool {
        let indirect = self.indirect_additions.get_or_default(site);

        if indirect.contains(binding) {
            return false;
        }

        indirect.insert(binding);

        true
    }

    pub(crate) fn binding_change(
        &mut self,
        model: &mut SemanticModel,
        function: FunctionId,
        binding: Binding,
    ) -> SlotId {
        let site = model.function(function).site;
        let changes = self.binding_changes.get_or_default(function);

        match changes.iter().find(|&&(candidate, _)| candidate == binding) {
            Some(&(_, slot)) => slot,
            None => {
                let slot = model.add_slot();

                changes.push((binding, slot));
                model.add_change(|| Dependency::Effects(site));

                slot
            }
        }
    }

    pub(crate) fn binding_changes(&self, function: FunctionId) -> Option<&[(Binding, SlotId)]> {
        self.binding_changes.get(&function).map(Vec::as_slice)
    }
}
