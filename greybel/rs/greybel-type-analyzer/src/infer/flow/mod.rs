mod access_path;
mod guard;
mod side_effect;
mod tracker;

use std::cmp::Ordering;

pub(crate) use self::access_path::AccessPath;
use self::access_path::MemberFactList;
pub(crate) use self::guard::{FactTable, Guard, GuardTable, KindSet};
use self::guard::{IsaTest, TypeofTest, VariantTest};
pub(crate) use self::side_effect::{SideEffect, SideEffectTable};
pub(crate) use self::tracker::Tracker;
use crate::infer::Inference;
use crate::model::SlotId;
use crate::types::TypeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fact {
    pub assignment: Option<TypeId>,
    pub kinds: KindSet,
    pub isa: IsaTest,
    pub literal: VariantTest,
    pub type_name: VariantTest,
    pub typeof_name: TypeofTest,
}

impl Fact {
    const DECLARED_TYPE: Self = Self {
        assignment: None,
        kinds: KindSet::ALL,
        isa: IsaTest::Unknown,
        literal: VariantTest::Unknown,
        type_name: VariantTest::Unknown,
        typeof_name: TypeofTest::Unknown,
    };
    const NO_ASSIGNMENT: Self = Self {
        assignment: Some(TypeId::NEVER),
        kinds: KindSet::ALL,
        isa: IsaTest::Unknown,
        literal: VariantTest::Unknown,
        type_name: VariantTest::Unknown,
        typeof_name: TypeofTest::Unknown,
    };
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct FactList(Vec<(SlotId, Fact)>);

impl FactList {
    fn position(&self, slot: SlotId) -> Result<usize, usize> {
        self.0
            .binary_search_by_key(&slot, |&(candidate, _)| candidate)
    }

    fn get(&self, slot: SlotId) -> Option<Fact> {
        self.position(slot).ok().map(|index| self.0[index].1)
    }

    fn get_or_insert(&mut self, slot: SlotId, fact: Fact) -> &mut Fact {
        let index = match self.position(slot) {
            Ok(index) => index,
            Err(index) => {
                self.0.insert(index, (slot, fact));

                index
            }
        };

        &mut self.0[index].1
    }

    fn insert(&mut self, slot: SlotId, fact: Fact) {
        *self.get_or_insert(slot, fact) = fact;
    }

    fn remove(&mut self, slot: SlotId) {
        if let Ok(index) = self.position(slot) {
            self.0.remove(index);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlowState {
    facts: FactList,
    members: MemberFactList,
    /// Sorted, because loops compare flow states.
    container_targets: Vec<(SlotId, TypeId)>,
    has_no_assignment_default: bool,
    reachable: bool,
}

impl Default for FlowState {
    fn default() -> Self {
        Self {
            facts: FactList::default(),
            members: MemberFactList::default(),
            container_targets: Vec::new(),
            has_no_assignment_default: false,
            reachable: true,
        }
    }
}

impl FlowState {
    pub(crate) fn program_start() -> Self {
        Self {
            has_no_assignment_default: true,
            ..Self::default()
        }
    }

    pub(crate) fn unreachable() -> Self {
        Self {
            reachable: false,
            ..Self::default()
        }
    }

    fn default_fact(&self) -> Fact {
        if self.has_no_assignment_default {
            Fact::NO_ASSIGNMENT
        } else {
            Fact::DECLARED_TYPE
        }
    }

    pub(crate) fn container_targets(&self, slot: SlotId) -> impl Iterator<Item = TypeId> + '_ {
        self.container_targets
            .iter()
            .filter(move |&&(candidate, _)| candidate == slot)
            .map(|&(_, target)| target)
    }

    pub(crate) fn add_container_target(&mut self, slot: SlotId, target: TypeId) {
        if let Err(index) = self.container_targets.binary_search(&(slot, target)) {
            self.container_targets.insert(index, (slot, target));
        }
    }

    pub(crate) fn clear_container_targets(&mut self, slot: SlotId) {
        self.container_targets
            .retain(|&(candidate, _)| candidate != slot);
    }

    pub(crate) fn is_reachable(&self) -> bool {
        self.reachable
    }

    pub(crate) fn set_unreachable(&mut self) {
        self.reachable = false;
    }

    pub(crate) fn fact(&self, slot: SlotId) -> Option<Fact> {
        let fact = self.facts.get(slot).unwrap_or(self.default_fact());

        (fact != Fact::DECLARED_TYPE).then_some(fact)
    }

    pub(crate) fn has_no_assignment(&self, slot: SlotId) -> bool {
        self.fact(slot)
            .is_some_and(|fact| fact.assignment == Some(TypeId::NEVER))
    }

    pub(crate) fn has_members(&self) -> bool {
        !self.members.is_empty()
    }

    pub(crate) fn clear_members(&mut self) {
        self.members.clear();
    }

    pub(crate) fn clear(&mut self, slot: SlotId) {
        self.members.clear_base(slot);

        if self.has_no_assignment_default {
            self.facts.insert(slot, Fact::DECLARED_TYPE);
        } else {
            self.facts.remove(slot);
        }
    }

    pub(crate) fn clear_all(&mut self) {
        self.facts.0.clear();
        self.members.clear();
        self.has_no_assignment_default = false;
    }

    pub(crate) fn clear_all_except(&mut self, retain: impl Fn(SlotId) -> bool) {
        self.facts.0.retain(|&(slot, _)| retain(slot));
        self.members.clear();
        self.has_no_assignment_default = false;
    }

    pub(crate) fn assign(&mut self, slot: SlotId, ty: TypeId) {
        self.members.clear_base(slot);
        self.facts.insert(
            slot,
            Fact {
                assignment: Some(ty),
                kinds: KindSet::ALL,
                isa: IsaTest::Unknown,
                literal: VariantTest::Unknown,
                type_name: VariantTest::Unknown,
                typeof_name: TypeofTest::Unknown,
            },
        );
    }
}

impl Inference<'_> {
    pub(crate) fn narrowed_type(&mut self, slot: SlotId) -> TypeId {
        match self.flow.state.fact(slot) {
            Some(fact) => self.fact_type(slot, fact),
            None => self.model.slot_type(slot),
        }
    }

    pub(crate) fn fact_type(&mut self, slot: SlotId, fact: Fact) -> TypeId {
        let ty = fact
            .assignment
            .unwrap_or_else(|| self.model.slot_type(slot));

        self.restricted_type(ty, fact)
    }

    pub(crate) fn join_flows(&mut self, mut left: FlowState, right: &FlowState) -> FlowState {
        if !left.reachable {
            return right.clone();
        }

        if !right.reachable {
            return left;
        }

        let has_no_assignment_default =
            left.has_no_assignment_default && right.has_no_assignment_default;
        let default_fact = if has_no_assignment_default {
            Fact::NO_ASSIGNMENT
        } else {
            Fact::DECLARED_TYPE
        };

        for &(slot, target) in &right.container_targets {
            left.add_container_target(slot, target);
        }

        let (left_default, right_default) = (left.default_fact(), right.default_fact());
        let mut facts = Vec::with_capacity(left.facts.0.len().max(right.facts.0.len()));
        let mut left_facts = left.facts.0.into_iter().peekable();
        let mut right_facts = right.facts.0.iter().copied().peekable();

        loop {
            let order = match (left_facts.peek(), right_facts.peek()) {
                (None, None) => break,
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(&(left_slot, _)), Some(&(right_slot, _))) => left_slot.cmp(&right_slot),
            };
            let (slot, left_fact, right_fact) = match order {
                Ordering::Less => {
                    let (slot, fact) = left_facts.next().expect("peeked");

                    (slot, fact, right_default)
                }
                Ordering::Greater => {
                    let (slot, fact) = right_facts.next().expect("peeked");

                    (slot, left_default, fact)
                }
                Ordering::Equal => {
                    let (slot, left_fact) = left_facts.next().expect("peeked");
                    let (_, right_fact) = right_facts.next().expect("peeked");

                    (slot, left_fact, right_fact)
                }
            };
            let fact = if left_fact == right_fact {
                left_fact
            } else {
                self.join_facts(slot, left_fact, right_fact)
            };

            if fact != default_fact {
                facts.push((slot, fact));
            }
        }

        let facts = FactList(facts);
        let members = self.join_members(left.members, &right.members);

        FlowState {
            facts,
            members,
            container_targets: left.container_targets,
            has_no_assignment_default,
            reachable: true,
        }
    }

    pub(super) fn restricted_type(&mut self, ty: TypeId, fact: Fact) -> TypeId {
        let ty =
            self.flow
                .guards
                .restrict_to_kinds(&mut self.types, self.program.api, ty, fact.kinds);
        let ty = self.restrict_to_isa(ty, fact.isa);
        let ty = self.restrict_to_type_name(ty, fact.type_name);
        let ty = self.restrict_to_typeof(ty, fact.typeof_name, fact.type_name);

        self.restrict_to_literals(ty, fact.literal)
    }

    fn join_facts(&mut self, slot: SlotId, left: Fact, right: Fact) -> Fact {
        if left == Fact::DECLARED_TYPE || right == Fact::DECLARED_TYPE {
            return Fact::DECLARED_TYPE;
        }

        if left.assignment.is_none() && right.assignment.is_none() {
            return Fact {
                assignment: None,
                kinds: left.kinds | right.kinds,
                isa: left.isa.or(right.isa),
                literal: left.literal.or(right.literal, &mut self.types),
                type_name: left.type_name.or(right.type_name, &mut self.types),
                typeof_name: left.typeof_name.or(right.typeof_name, &mut self.types),
            };
        }

        let left_type = self.fact_type(slot, left);
        let right_type = self.fact_type(slot, right);
        let union = self.types.union(left_type, right_type);

        Fact {
            assignment: Some(self.merge_generic_instances(union)),
            kinds: KindSet::ALL,
            isa: IsaTest::Unknown,
            literal: VariantTest::Unknown,
            type_name: VariantTest::Unknown,
            typeof_name: TypeofTest::Unknown,
        }
    }

    pub(crate) fn join_all_flows(
        &mut self,
        states: impl IntoIterator<Item = FlowState>,
    ) -> FlowState {
        let mut states = states.into_iter();
        let Some(mut state_union) = states.next() else {
            return FlowState::unreachable();
        };

        for state in states {
            state_union = self.join_flows(state_union, &state);
        }

        state_union
    }

    pub(crate) fn widen_fact(&mut self, slot: SlotId, ty: TypeId) {
        self.flow.state.members.clear_base(slot);

        let Some(Fact {
            assignment: Some(assignment),
            kinds,
            isa,
            literal,
            type_name,
            typeof_name,
        }) = self.flow.state.fact(slot)
        else {
            return;
        };
        let union = self.types.union(assignment, ty);
        let wider = self.merge_generic_instances(union);

        self.flow.state.facts.insert(
            slot,
            Fact {
                assignment: Some(wider),
                kinds,
                isa,
                literal,
                type_name,
                typeof_name,
            },
        );
    }
}
