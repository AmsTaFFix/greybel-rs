use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::Tracker;
use crate::infer::{Inference, Program};
use crate::model::{DocumentIndex, FunctionId, NameId, ScopeId, SemanticModel, Site, SlotId};
use crate::types::FunctionRef;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SideEffect {
    outer_slots: FxHashSet<SlotId>,
    any_variable: bool,
    member_names: FxHashSet<NameId>,
    any_member: bool,
    callees: FxHashSet<Site>,
}

impl SideEffect {
    fn extend(&mut self, other: &Self) {
        self.outer_slots.extend(&other.outer_slots);
        self.any_variable |= other.any_variable;
        self.member_names.extend(&other.member_names);
        self.any_member |= other.any_member;
    }

    fn has_same_variables(&self, other: &Self) -> bool {
        self.outer_slots == other.outer_slots && self.any_variable == other.any_variable
    }
}

#[derive(Debug, Default)]
pub(crate) struct SideEffectTable(FxHashMap<Site, SideEffect>);

impl SideEffectTable {
    fn get(&self, site: Site) -> Option<&SideEffect> {
        self.0.get(&site)
    }

    fn add(&mut self, site: Site, side_effect: &SideEffect) {
        self.0.entry(site).or_default().extend(side_effect);
    }

    pub(crate) fn has_same_variables(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(site, left)| {
                other
                    .0
                    .get(site)
                    .is_some_and(|right| left.has_same_variables(right))
            })
    }

    pub(crate) fn close_member_writes(&mut self) {
        let side_effects = &mut self.0;
        let sites: Vec<Site> = side_effects.keys().copied().collect();
        let mut names: Vec<NameId> = Vec::new();
        let mut has_changes = true;

        while has_changes {
            has_changes = false;

            for &site in &sites {
                let mut any_member = false;

                names.clear();

                for callee in &side_effects[&site].callees {
                    if let Some(callee) = side_effects.get(callee) {
                        names.extend(&callee.member_names);
                        any_member |= callee.any_member;
                    }
                }

                let side_effect = side_effects.get_mut(&site).expect("a site of the map");
                let count = side_effect.member_names.len();

                side_effect.member_names.extend(names.drain(..));
                has_changes |= side_effect.member_names.len() != count
                    || any_member && !side_effect.any_member;
                side_effect.any_member |= any_member;
            }
        }
    }
}

pub(crate) struct SideEffectFrame {
    scope: Option<ScopeId>,
    side_effect: SideEffect,
}

impl Tracker {
    pub(crate) fn begin_side_effect(&mut self, scope: Option<ScopeId>) {
        self.side_effect_stack.push(SideEffectFrame {
            scope,
            side_effect: SideEffect::default(),
        });
    }

    fn end_side_effect(&mut self) -> SideEffect {
        self.side_effect_stack
            .pop()
            .expect("began the side effect")
            .side_effect
    }

    pub(crate) fn add_assignment(&mut self, scope: ScopeId, slot: SlotId) {
        if let Some(frame) = self.side_effect_stack.last_mut()
            && frame.scope != Some(scope)
        {
            frame.side_effect.outer_slots.insert(slot);
        }
    }

    pub(crate) fn add_mutation(&mut self, model: &SemanticModel, slot: SlotId) {
        let Some(frame) = self.side_effect_stack.last_mut() else {
            return;
        };
        let is_own = match frame.scope {
            Some(ScopeId::Function(function)) => {
                Self::own_slots(&mut self.own_slots, model, function)
                    .binary_search(&slot)
                    .is_ok()
            }
            _ => false,
        };

        if !is_own {
            frame.side_effect.outer_slots.insert(slot);
        }
    }

    pub(crate) fn add_member_assignment(&mut self, name: Option<NameId>) {
        let Some(frame) = self.side_effect_stack.last_mut() else {
            return;
        };

        match name {
            Some(name) => {
                frame.side_effect.member_names.insert(name);
            }
            None => frame.side_effect.any_member = true,
        }
    }

    pub(crate) fn add_unknown_assignment(
        &mut self,
        program: &Program<'_>,
        model: &SemanticModel,
        scope: ScopeId,
    ) {
        self.clear_outer_facts(program, model, scope);

        if let Some(frame) = self.side_effect_stack.last_mut() {
            frame.side_effect.any_variable = true;
        }
    }

    fn apply_function_side_effect(
        &mut self,
        program: &Program<'_>,
        model: &SemanticModel,
        scope: ScopeId,
        site: Site,
        current: Option<&SideEffect>,
        previous: Option<&SideEffect>,
    ) {
        if let Some(frame) = self.side_effect_stack.last_mut() {
            frame.side_effect.callees.insert(site);
        }

        let any_variable = match current.or(previous) {
            Some(side_effect) => side_effect.any_variable,
            None => return,
        };

        if any_variable {
            self.add_unknown_assignment(program, model, scope);
        }

        if !any_variable && let Some(variables) = current.or(previous) {
            for &slot in &variables.outer_slots {
                self.state.clear(slot);
            }

            if let Some(frame) = self.side_effect_stack.last_mut() {
                frame.side_effect.outer_slots.extend(&variables.outer_slots);
            }
        }

        if !self.state.has_members() {
            return;
        }

        for side_effect in [current, previous].into_iter().flatten() {
            if side_effect.any_member {
                return self.state.clear_members();
            }

            for &name in &side_effect.member_names {
                self.clear_member_facts(name);
            }
        }
    }

    pub(crate) fn apply_side_effect(
        &mut self,
        program: &Program<'_>,
        model: &SemanticModel,
        scope: ScopeId,
        side_effect: &SideEffect,
    ) {
        if side_effect.any_variable {
            self.clear_outer_facts(program, model, scope);
        } else {
            for &slot in &side_effect.outer_slots {
                self.state.clear(slot);
            }
        }

        if side_effect.any_member {
            self.state.clear_members();
        } else {
            for &name in &side_effect.member_names {
                self.clear_member_facts(name);
            }
        }

        self.extend_side_effect(side_effect);
    }

    fn clear_outer_facts(&mut self, program: &Program<'_>, model: &SemanticModel, scope: ScopeId) {
        let ScopeId::Function(function) = scope else {
            return self.state.clear_all();
        };

        if self.binding_use(program, model, function).has_scope_access {
            return self.state.clear_all();
        }

        let own = Self::own_slots(&mut self.own_slots, model, function);

        self.state
            .clear_all_except(|slot| own.binary_search(&slot).is_ok());
    }

    fn own_slots<'a>(
        cache: &'a mut FxHashMap<FunctionId, Vec<SlotId>>,
        model: &SemanticModel,
        function: FunctionId,
    ) -> &'a [SlotId] {
        let scope = ScopeId::Function(function);
        let count = model.variable_count(scope);

        if cache.get(&function).is_none_or(|own| own.len() != count) {
            let mut own: Vec<SlotId> = model.variables(scope).map(|(_, slot)| slot).collect();

            own.sort_unstable();
            cache.insert(function, own);
        }

        &cache[&function]
    }

    fn extend_side_effect(&mut self, side_effect: &SideEffect) {
        if let Some(frame) = self.side_effect_stack.last_mut() {
            frame.side_effect.extend(side_effect);
        }
    }
}

impl Inference<'_> {
    pub(crate) fn end_function_side_effect(&mut self, site: Site) {
        let side_effect = self.flow.end_side_effect();

        self.pass.function_side_effects.add(site, &side_effect);
    }

    pub(crate) fn end_document_side_effect(&mut self, document: DocumentIndex) -> Rc<SideEffect> {
        let side_effect = Rc::new(self.flow.end_side_effect());

        self.flow.extend_side_effect(&side_effect);
        self.pass
            .document_side_effects
            .insert(document, side_effect.clone());

        side_effect
    }

    pub(crate) fn document_side_effect(&self, document: DocumentIndex) -> Option<Rc<SideEffect>> {
        self.pass.document_side_effects.get(&document).cloned()
    }

    pub(crate) fn apply_call_side_effect(&mut self, function: FunctionRef) {
        let site = match function {
            FunctionRef::Any => {
                return self.flow.add_unknown_assignment(
                    &self.program,
                    &self.model,
                    self.position.scope,
                );
            }
            FunctionRef::Body(id) => self.model.function(id).site,
            FunctionRef::Api(_) | FunctionRef::ApiMethod(_) | FunctionRef::Signature(_) => return,
        };

        self.flow.apply_function_side_effect(
            &self.program,
            &self.model,
            self.position.scope,
            site,
            self.pass.function_side_effects.get(site),
            self.previous.function_side_effects.get(site),
        );
    }
}
