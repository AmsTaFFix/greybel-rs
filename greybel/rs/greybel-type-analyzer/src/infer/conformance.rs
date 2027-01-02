use greybel_core::{NodeId, NodeKind};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Inference;
use super::call::CallSite;
use super::generic::{BindingTable, Evidence};
use super::pass::ContainerUse;
use super::validation::AcceptanceTable;
use crate::member_access::MemberAccess;
use crate::model::{KeyRef, MapId, MapOrigin, SignatureType, SlotId};
use crate::types::{ApiFunction, FunctionRef, Type, TypeId};

impl Inference<'_> {
    pub(super) fn add_conformance(&mut self, value: TypeId, target: TypeId) {
        if value != target && self.has_custom_types() {
            self.pass
                .findings
                .conformances
                .insert((self.position.unit, (value, target)));
        }
    }

    /// Unlike objects, lists and maps have no identity in their types, so `target` is also recorded for items
    /// added to the container in `node`.
    pub(super) fn add_node_conformance(&mut self, node: NodeId, value: TypeId, target: TypeId) {
        self.add_conformance(value, target);

        if !self.has_custom_types() || !self.has_container_slot(node, value) {
            return;
        }

        for slot in self.target_slots(node) {
            let container = self.container_use(slot, target);

            self.pass
                .findings
                .container_targets
                .insert((self.position.unit, container));

            if container.is_local {
                self.flow.state.add_container_target(slot, target);
            }
        }
    }

    pub(super) fn add_assignment_conformances(
        &mut self,
        variable: NodeId,
        init: NodeId,
        value: TypeId,
    ) {
        if !self.has_container_slot(init, value) {
            return;
        }

        let key =
            MemberAccess::from_node(self.ast(), variable).map_or(variable, |access| access.key);

        for slot in self.references.slots(self.position.site(key)).to_vec() {
            let target = if self.declarations.property_types.contains_key(&slot) {
                Some(self.model.slot_type(slot))
            } else {
                self.declarations.variable_types.get(&slot).copied()
            };

            if let Some(target) = target {
                self.add_node_conformance(init, value, target);
            }
        }
    }

    pub(super) fn add_container_conformances(&mut self, slot: SlotId, container_type: TypeId) {
        if !self.has_custom_types() {
            return;
        }

        let container = self.container_use(slot, container_type);

        self.pass
            .findings
            .container_mutations
            .insert((self.position.unit, container));

        if container.is_local {
            for target in self.flow.state.container_targets(slot).collect::<Vec<_>>() {
                self.add_conformance(container_type, target);
            }
        }
    }

    fn container_use(&self, slot: SlotId, container_type: TypeId) -> ContainerUse {
        ContainerUse {
            slot,
            container_type,
            is_local: self
                .model
                .variables(self.position.scope)
                .any(|(_, variable)| variable == slot),
        }
    }

    fn has_container_slot(&self, node: NodeId, value: TypeId) -> bool {
        let node = MemberAccess::strip_parentheses(self.ast(), node);

        matches!(
            self.ast().kind(node),
            NodeKind::Identifier(_) | NodeKind::Member(_) | NodeKind::Index(_)
        ) && self
            .types
            .variants(value)
            .any(|variant| matches!(self.types.get(variant), Type::List(_) | Type::Map { .. }))
    }

    fn has_custom_types(&self) -> bool {
        self.model.custom_types().next().is_some()
    }

    pub(super) fn add_argument_conformances(&mut self, function: FunctionRef, site: &CallSite<'_>) {
        if site.arguments.is_empty() || !self.has_custom_types() {
            return;
        }

        let targets = match function {
            FunctionRef::Api(api) => self.item_targets(api, site),
            FunctionRef::ApiMethod(_) => return,
            _ => {
                let Some(signature) = self.model.signature(function, site.method) else {
                    return;
                };

                signature
                    .parameters
                    .iter()
                    .map(|parameter| match parameter.ty {
                        SignatureType::Value(ty) if parameter.has_annotation => Some(ty),
                        _ => None,
                    })
                    .collect()
            }
        };

        for ((&argument, &node), target) in
            site.arguments.iter().zip(site.argument_nodes).zip(targets)
        {
            if let Some(target) = target {
                self.add_node_conformance(node, argument, target);
            }
        }
    }

    /// Per-parameter targets for item arguments after substituting receiver bindings; parameters
    /// without type parameters are `None`.
    fn item_targets(&mut self, api: ApiFunction, site: &CallSite<'_>) -> Vec<Option<TypeId>> {
        let has_container_argument = site
            .arguments
            .iter()
            .zip(site.argument_nodes)
            .any(|(&argument, &node)| self.has_container_slot(node, argument));
        let (true, Some(receiver)) = (has_container_argument, site.receiver) else {
            return Vec::new();
        };
        let Some(pattern) = self.lookup().api_receiver_type(api) else {
            return Vec::new();
        };
        let mut evidence = Evidence::default();

        self.bind(pattern, receiver.ty, &mut evidence);

        let bindings: BindingTable = evidence
            .into_iter()
            .map(|(name, types)| {
                let ty = self.types.union_all(types);

                (name, ty)
            })
            .collect();
        let parameters = self.lookup().api_parameter_types(api);

        parameters
            .iter()
            .map(|&parameter| {
                self.has_type_parameters(parameter)
                    .then(|| self.substitute(parameter, &bindings))
            })
            .collect()
    }

    pub(super) fn link_members(&mut self) {
        let mut stack: Vec<(TypeId, TypeId)> = self
            .pass
            .findings
            .conformances
            .drain()
            .map(|(_, pair)| pair)
            .collect();

        stack.extend(self.find_non_local_conformances());

        let mut visited_pairs = FxHashSet::default();
        let mut links: FxHashSet<(SlotId, SlotId)> = self.find_generic_member_pairs().collect();

        while let Some((value, target)) = stack.pop() {
            if value == target || !visited_pairs.insert((value, target)) {
                continue;
            }

            let targets: Vec<TypeId> = self.types.variants(target).collect();
            let target_maps: Vec<MapId> = self.types.object_maps(target).collect();

            for value in self.types.variants(value).collect::<Vec<_>>() {
                if let &Type::Object(map) = self.types.get(value) {
                    for target in self.find_closest_maps(map, &target_maps) {
                        for (member, declaration) in self.find_member_pairs(map, target) {
                            links.insert((member, declaration));
                            stack.push((
                                self.model.slot_type(member),
                                self.model.slot_type(declaration),
                            ));
                        }
                    }
                }

                for &target in &targets {
                    match (self.types.get(value), self.types.get(target)) {
                        (&Type::List(value), &Type::List(target))
                        | (&Type::Map { value, .. }, &Type::Map { value: target, .. }) => {
                            stack.push((value, target));
                        }
                        (&Type::Object(map), &Type::Map { value: target, .. }) => {
                            let (_, value) = self.entry_types(map);

                            stack.push((value, target));
                        }
                        (&Type::Function(value), &Type::Function(target)) => {
                            let value = self.lookup().return_type(value);
                            let target = self.lookup().return_type(target);

                            stack.push((value, target));
                        }
                        _ => {}
                    }
                }
            }
        }

        let mut links: Vec<(SlotId, SlotId)> = links.into_iter().collect();

        links.sort_unstable();

        for (member, declaration) in links {
            self.model.add_member_link(member, declaration);
        }
    }

    /// A function can run before or after a container is stored in a property or another scope's
    /// variable. Local variables are matched from flow state in `add_container_conformances`.
    fn find_non_local_conformances(&self) -> Vec<(TypeId, TypeId)> {
        let mut targets: FxHashMap<SlotId, Vec<ContainerUse>> = FxHashMap::default();

        for &(_, target) in &self.pass.findings.container_targets {
            targets.entry(target.slot).or_default().push(target);
        }

        self.pass
            .findings
            .container_mutations
            .iter()
            .flat_map(|&(_, mutation)| {
                targets
                    .get(&mutation.slot)
                    .into_iter()
                    .flatten()
                    .filter(move |target| !(mutation.is_local && target.is_local))
                    .map(move |target| (mutation.container_type, target.container_type))
            })
            .collect()
    }

    fn find_generic_member_pairs(&self) -> impl Iterator<Item = (SlotId, SlotId)> + use<'_> {
        self.model
            .maps()
            .filter_map(|map| match self.model.map(map).origin {
                MapOrigin::GenericInstance(id) => {
                    Some((map, self.model.generic_instance(id).generic))
                }
                _ => None,
            })
            .flat_map(|(map, generic)| {
                let generic_entries = &self.model.map(generic).entries;

                self.model
                    .map(map)
                    .entries
                    .iter()
                    .filter_map(|(key, &slot)| Some((slot, *generic_entries.get(key)?)))
            })
    }

    /// Maps of `targets` with the fewest absent required members: a value stored as `Circle | Square` is usually
    /// only one of them.
    pub(super) fn find_closest_maps(&self, map: MapId, targets: &[MapId]) -> Vec<MapId> {
        let counts: Vec<usize> = targets
            .iter()
            .map(|&target| self.count_absent_members(map, target))
            .collect();
        let lowest_count = counts.iter().min();

        targets
            .iter()
            .zip(&counts)
            .filter(|&(&target, count)| target != map && Some(count) == lowest_count)
            .map(|(&target, _)| target)
            .collect()
    }

    fn count_absent_members(&self, map: MapId, target: MapId) -> usize {
        self.absent_members(&[map], target, |actual, declared| {
            self.is_assignable(actual, declared)
        })
        .count()
    }

    /// Whether one of `maps` has each required member of `target`.
    pub(super) fn has_required_members(
        &self,
        maps: &[MapId],
        target: MapId,
        results: &mut AcceptanceTable,
    ) -> bool {
        self.absent_members(maps, target, |actual, declared| {
            self.is_accepted(actual, declared, results)
                || self.is_result_accepted(actual, declared, results)
        })
        .next()
        .is_none()
    }

    /// Whether `actual` is a function whose result is accepted as `declared`: reading it without `@` calls it, with no
    /// arguments.
    fn is_result_accepted(
        &self,
        actual: TypeId,
        declared: TypeId,
        results: &mut AcceptanceTable,
    ) -> bool {
        self.types.function_refs(actual).any(|function| {
            let Some(signature) = self.model.signature(function, true) else {
                return true;
            };
            let is_callable = signature
                .parameters
                .iter()
                .all(|parameter| parameter.optional || parameter.default.is_some());

            is_callable
                && match signature.returns {
                    SignatureType::Value(returns) => self.is_accepted(returns, declared, results),
                    SignatureType::Guard { .. } => {
                        self.is_accepted(TypeId::NUMBER, declared, results)
                    }
                    SignatureType::Api(_) => true,
                }
        })
    }

    fn absent_members<'a>(
        &'a self,
        maps: &'a [MapId],
        target: MapId,
        mut is_accepted: impl FnMut(TypeId, TypeId) -> bool + 'a,
    ) -> impl Iterator<Item = SlotId> + 'a {
        let declarations = if maps == [target] {
            Vec::new()
        } else {
            self.model.isa_chain(&self.types, target)
        };

        declarations
            .into_iter()
            .filter(|&declaration| self.model.is_custom_type_map(declaration))
            .flat_map(|declaration| {
                self.model
                    .map_with_entries(declaration)
                    .entries
                    .iter()
                    .map(move |(key, &slot)| (declaration, key.as_key_ref(), slot))
            })
            .filter(move |&(declaration, key, slot)| {
                !self.is_optional_entry(declaration, key)
                    && !maps.iter().any(|&map| {
                        self.model
                            .member_slots(&self.types, map, key)
                            .iter()
                            .any(|&member| {
                                is_accepted(
                                    self.model.slot_type(member),
                                    self.model.slot_type(slot),
                                )
                            })
                    })
            })
            .map(|(_, _, slot)| slot)
    }

    fn is_optional_entry(&self, map: MapId, key: KeyRef<'_>) -> bool {
        let map = match self.model.map(map).origin {
            MapOrigin::GenericInstance(id) => self.model.generic_instance(id).generic,
            _ => map,
        };

        matches!(key, KeyRef::String(name) if self.declarations.is_optional_member(map, name))
    }

    pub(super) fn find_member_pairs(&self, map: MapId, target: MapId) -> Vec<(SlotId, SlotId)> {
        let mut pairs = Vec::new();

        for declaration in self.model.isa_chain(&self.types, target) {
            if !self.model.is_custom_type_map(declaration) {
                continue;
            }

            for (key, &slot) in &self.model.map_with_entries(declaration).entries {
                let members = self.model.member_slots(&self.types, map, key.as_key_ref());

                pairs.extend(
                    members
                        .iter()
                        .filter(|&&member| member != slot)
                        .map(|&member| (member, slot)),
                );
            }
        }

        pairs
    }
}
