//! A function whose comment gives the type of every parameter and of the result, each without `any`, is taken at its
//! word: a call gives the declared result, whichever other function its member holds too, such as the fake that a test
//! puts there. Also a declared property keeps its type when a value is assigned.
//!
//! What a value has beyond its declared type is kept, as only the type of the value leads to it: a member that the
//! declared type lacks, an object in the place of an API type, or the body of a function.

use greybel_core::ast::NodeFieldContainer;
use greybel_core::{NodeId, NodeKind};
use rustc_hash::FxHashSet;

use super::Inference;
use super::call::CallSite;
use crate::member_access::MemberAccess;
use crate::model::{CallContext, FunctionId, KeyRef, MapId, MapOrigin, ScopeId, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

impl Inference<'_> {
    /// Whether `ty` contains no `any`, no type parameter and no function without a signature.
    pub(super) fn is_strong(&self, ty: TypeId) -> bool {
        ty != TypeId::UNKNOWN
            && !self.types.contains(ty, &|shape| match *shape {
                Type::Any
                | Type::Unknown
                | Type::TypeParameter { .. }
                | Type::Function(FunctionRef::Any) => true,
                Type::Function(FunctionRef::Signature(id)) => {
                    let function = self.model.declared_function(id);

                    !self.is_strong(function.return_type)
                        || function
                            .parameters
                            .iter()
                            .any(|parameter| !self.is_strong(parameter.ty))
                }
                Type::Object(map) => match self.model.map(map).origin {
                    MapOrigin::GenericInstance(id) => self
                        .model
                        .generic_instance(id)
                        .arguments
                        .iter()
                        .any(|&argument| !self.is_strong(argument)),
                    _ => false,
                },
                _ => false,
            })
    }

    /// Whether the comment of `function` gives the type of each parameter, except for `self`, and of the result.
    pub(super) fn is_trusted(&self, function: FunctionId) -> bool {
        let data = self.model.function(function);

        if data.doc.is_none() {
            return false;
        }

        let has_parameter_types = data.parameters(true).iter().all(|parameter| {
            self.declared_parameter_type(parameter.slot)
                .is_some_and(|ty| self.is_strong(ty))
        });

        has_parameter_types
            && if data.doc.as_ref().is_some_and(|doc| doc.returns.is_some()) {
                self.is_strong(self.model.slot_type(data.return_slot))
            } else {
                !self.returns_value(function)
            }
    }

    fn declared_parameter_type(&self, slot: SlotId) -> Option<TypeId> {
        // The slot gets its type together with the declaration, which nothing else notes for a shared function.
        self.model.known_slot_type(slot)?;

        self.declarations.variable_types.get(&slot).copied()
    }

    fn returns_value(&self, function: FunctionId) -> bool {
        let site = self.model.function(function).site;
        let ast = self.program.ast(site.document);

        ast.kind(site.node).as_scope().is_none_or(|scope| {
            ast.list(scope.scope().return_statements)
                .iter()
                .any(|&node| {
                    matches!(ast.kind(node), NodeKind::Return(statement) if statement.argument.is_some())
                })
        })
    }

    /// `add_contracts` for the function literal `init`, whose body is inferred before `target` is assigned.
    pub(super) fn add_literal_contracts(&mut self, target: NodeId, init: NodeId) {
        let ast = self.ast();
        let (NodeKind::Member(member), NodeKind::Function(_)) = (ast.kind(target), ast.kind(init))
        else {
            return;
        };
        let Some(name) = self.identifier_name(member.identifier) else {
            return;
        };
        let Some(base) = self.path_type(member.base) else {
            return;
        };
        let slots: Vec<SlotId> = self
            .types
            .object_maps(base)
            .filter_map(|map| self.model.own_entry(map, KeyRef::String(name)))
            .collect();

        if slots.is_empty() {
            return;
        }

        let function = self.function_id(init);
        let value = self.types.function(FunctionRef::Body(function));

        for slot in slots {
            self.add_contracts(slot, value);
        }
    }

    /// The type of a variable or of a member of one, without the effects of `infer_value`.
    fn path_type(&mut self, node: NodeId) -> Option<TypeId> {
        match self.ast().kind(node) {
            NodeKind::Identifier(_) => {
                let name = self.identifier_name_id(node)?;
                let slot = self.resolve_variable(name)?;

                Some(self.model.slot_type(slot))
            }
            NodeKind::Member(member) => {
                let base = self.path_type(member.base)?;
                let name = self.identifier_name(member.identifier)?;

                Some(self.lookup().member_type(base, KeyRef::String(name)))
            }
            _ => None,
        }
    }

    /// Notes that the functions of `value`, which is assigned to `slot`, stand in for the trusted ones there. Their
    /// parameters without a type get the declared ones.
    pub(super) fn add_contracts(&mut self, slot: SlotId, value: TypeId) {
        let stand_ins: Vec<FunctionId> = self.bodies(value).collect();

        if stand_ins.is_empty() {
            return;
        }

        let Some(current) = self.model.known_slot_type(slot) else {
            return;
        };
        let contracts: Vec<FunctionId> = self
            .bodies(current)
            .filter(|&function| {
                !stand_ins.contains(&function)
                    && self.belongs_to(function, slot)
                    && self.is_trusted(function)
            })
            .collect();

        if contracts.is_empty() {
            return;
        }

        for stand_in in stand_ins {
            for &contract in &contracts {
                self.pass.has_changes |= self.declarations.add_contract(stand_in, contract);

                let value = self.types.function(FunctionRef::Body(stand_in));
                let target = self.types.function(FunctionRef::Body(contract));

                self.add_conformance(value, target);

                let receiver = self.model.function(stand_in).receiver_slot;
                let contract_receiver = self.model.function(contract).receiver_slot;

                self.widen(receiver, self.model.slot_type(contract_receiver));
            }

            self.declare_parameters(stand_in);
        }
    }

    fn bodies(&self, ty: TypeId) -> impl Iterator<Item = FunctionId> + '_ {
        self.types
            .function_refs(ty)
            .filter_map(|function| match function {
                FunctionRef::Body(id) => Some(id),
                _ => None,
            })
    }

    /// Whether `slot` is no second place of `function`, which is defined at a member. A test can keep the functions
    /// that it replaces in one list, and then each of them seems to come back to the members of all.
    fn belongs_to(&self, function: FunctionId, slot: SlotId) -> bool {
        let site = self.model.function(function).site;
        let ast = self.program.ast(site.document);
        let NodeKind::Function(declaration) = ast.kind(site.node) else {
            return false;
        };
        let Some(NodeKind::Assignment(assignment)) = declaration
            .assignment
            .map(|assignment| ast.kind(assignment))
        else {
            return true;
        };
        let Some(access) = MemberAccess::from_node(ast, assignment.variable) else {
            return true;
        };
        let definition = Site {
            document: site.document,
            node: access.key,
        };

        self.references.slots(definition).contains(&slot)
    }

    /// The parameters of a named function are inferred as `any` before the function is assigned somewhere.
    fn declare_parameters(&mut self, function: FunctionId) {
        let data = self.model.function(function);

        if data.context.is_some() {
            return;
        }

        let slots: Vec<SlotId> = data
            .parameters
            .iter()
            .filter(|parameter| {
                !data.has_written_type(parameter)
                    && self.model.written_slot_type(parameter.slot) == Some(TypeId::ANY)
            })
            .map(|parameter| parameter.slot)
            .collect();

        for slot in slots {
            if let Some(ty) = self.contract_type(function, slot) {
                self.pass.has_changes |= self.model.replace_slot_type(slot, ty);
            }
        }
    }

    /// The type of a parameter whose default value has `inferred_type`, or `any` without one: the declared type too if
    /// its function stands in for a trusted one. A type of its own goes first, as do the arguments of a call context.
    pub(super) fn with_contract_type(
        &mut self,
        function: FunctionId,
        slot: SlotId,
        inferred_type: TypeId,
    ) -> TypeId {
        let data = self.model.function(function);
        let has_own_type = self.model.bound_arguments(function).is_some()
            || data
                .parameters
                .iter()
                .any(|parameter| parameter.slot == slot && data.has_written_type(parameter));

        match self.contract_type(function, slot) {
            Some(ty) if !has_own_type && inferred_type == TypeId::ANY => ty,
            Some(ty) if !has_own_type => self.types.union(ty, inferred_type),
            _ => inferred_type,
        }
    }

    /// The type "ty" of a member of "base". A parameter that only a contract types can hold more than the contract
    /// says, so a member which is absent there is "any".
    pub(super) fn with_undeclared_member(&mut self, base: NodeId, ty: TypeId) -> TypeId {
        let ScopeId::Function(function) = self.position.scope else {
            return ty;
        };

        if ty != TypeId::UNKNOWN || self.declarations.contracts(function).is_empty() {
            return ty;
        }

        let Some(slot) = self
            .identifier_name_id(base)
            .and_then(|name| self.resolve_variable(name))
        else {
            return ty;
        };
        let data = self.model.function(function);
        let has_contract_type = self.model.bound_arguments(function).is_none()
            && data
                .parameters
                .iter()
                .any(|parameter| parameter.slot == slot && !data.has_written_type(parameter));

        if has_contract_type { TypeId::ANY } else { ty }
    }

    /// The declared type of a parameter without one of its own, if its function stands in for trusted ones.
    fn contract_type(&mut self, function: FunctionId, slot: SlotId) -> Option<TypeId> {
        let contracts = self.declarations.contracts(function);

        if contracts.is_empty() {
            return None;
        }

        let position = self
            .model
            .function(function)
            .parameters(true)
            .iter()
            .position(|parameter| parameter.slot == slot)?;
        let types: Vec<TypeId> = contracts
            .iter()
            .filter_map(|&contract| {
                let parameter = self
                    .model
                    .function(contract)
                    .parameters(true)
                    .get(position)?;

                self.declared_parameter_type(parameter.slot)
            })
            .collect();
        let ty = self.types.union_all(types);

        (ty != TypeId::UNKNOWN).then_some(ty)
    }

    /// The functions of `callee` that stand in for a trusted one there, each with the declared result.
    pub(super) fn stand_ins(&mut self, callee: TypeId) -> Vec<(FunctionId, Vec<FunctionId>)> {
        if !self.types.is_union(callee) {
            return Vec::new();
        }

        let functions: Vec<FunctionId> = self.bodies(callee).collect();

        functions
            .iter()
            .filter(|&&function| {
                !self.declarations.contracts(function).is_empty() && !self.is_trusted(function)
            })
            .filter_map(|&function| {
                let contracts: Vec<FunctionId> = self
                    .declarations
                    .contracts(function)
                    .iter()
                    .copied()
                    .filter(|contract| functions.contains(contract) && self.is_trusted(*contract))
                    .collect();

                (!contracts.is_empty()).then_some((function, contracts))
            })
            .collect()
    }

    /// The result of a call of `function`, which stands in for `contracts`.
    pub(super) fn call_stand_in(
        &mut self,
        function: FunctionId,
        contracts: &[FunctionId],
        site: &CallSite<'_>,
    ) -> TypeId {
        let declared: Vec<TypeId> = contracts
            .iter()
            .map(|&contract| self.lookup().return_type(FunctionRef::Body(contract)))
            .collect();
        let declared = self.types.union_all(declared);
        let result = self.lookup().return_type(FunctionRef::Body(function));

        // `any` tells nothing of the objects that the body returns for the arguments of this call.
        if !self.has_any(result) && self.is_covered(result, declared) {
            self.add_uncovered_argument_references(function, site);
            self.apply_call_effects(FunctionRef::Body(function), None, site);

            return declared;
        }

        let result = self.call_function(FunctionRef::Body(function), site);

        self.add_conformance(result, declared);

        let variants: Vec<TypeId> = self
            .types
            .variants(result)
            .filter(|&variant| !self.is_covered(variant, declared))
            .chain([declared])
            .collect();

        self.types.union_all(variants)
    }

    /// The body of `function` has the declared types for its parameters, which an argument can go beyond.
    pub(super) fn add_uncovered_argument_references(
        &mut self,
        function: FunctionId,
        site: &CallSite<'_>,
    ) {
        if self.declarations.contracts(function).is_empty() {
            return;
        }

        let data = self.model.function(function);
        let parameters: Vec<TypeId> = data
            .parameters
            .iter()
            .map(|parameter| self.model.slot_type(parameter.slot))
            .collect();
        let shift = data.parameters.len() - data.parameters(site.method).len();
        let arguments: Vec<Option<TypeId>> = (0..parameters.len())
            .map(|position| {
                let argument = *site.arguments.get(position.checked_sub(shift)?)?;

                (!self.is_covered(argument, parameters[position])).then_some(argument)
            })
            .collect();

        if arguments.iter().any(Option::is_some) {
            self.add_member_references(&CallContext {
                function,
                receiver: None,
                arguments,
            });
        }
    }

    /// Whether each link that `value` gives to a member or to a function also exists through `declared`.
    pub(super) fn is_covered(&self, value: TypeId, declared: TypeId) -> bool {
        self.is_covered_from(value, declared, &mut FxHashSet::default())
    }

    fn is_covered_from(
        &self,
        value: TypeId,
        declared: TypeId,
        visited: &mut FxHashSet<(TypeId, TypeId)>,
    ) -> bool {
        if value == declared || !visited.insert((value, declared)) {
            return true;
        }

        let is_inner_covered =
            |value: TypeId,
             visited: &mut FxHashSet<(TypeId, TypeId)>,
             inner: &dyn Fn(&Type) -> Option<TypeId>| {
                let mut targets = self
                    .types
                    .variants(declared)
                    .filter_map(|variant| inner(self.types.get(variant)))
                    .peekable();

                if targets.peek().is_none() {
                    return !self.contains_object(value);
                }

                targets.any(|target| self.is_covered_from(value, target, visited))
            };

        self.types
            .variants(value)
            .all(|variant| match *self.types.get(variant) {
                Type::Object(map) => self.is_object_covered(map, declared, visited),
                Type::List(item) => is_inner_covered(item, visited, &|shape| match shape {
                    Type::List(item) => Some(*item),
                    _ => None,
                }),
                Type::Map { value, .. } => is_inner_covered(value, visited, &|shape| match shape {
                    Type::Map { value, .. } => Some(*value),
                    _ => None,
                }),
                Type::Function(FunctionRef::Body(_)) => self
                    .types
                    .variants(declared)
                    .any(|target| target == variant),
                _ => true,
            })
    }

    fn contains_object(&self, ty: TypeId) -> bool {
        self.types
            .contains(ty, &|shape| matches!(shape, Type::Object(_)))
    }

    fn is_object_covered(
        &self,
        map: MapId,
        declared: TypeId,
        visited: &mut FxHashSet<(TypeId, TypeId)>,
    ) -> bool {
        let targets: Vec<MapId> = self.types.object_maps(declared).collect();

        if targets.contains(&map) {
            return true;
        }

        self.find_closest_maps(map, &targets)
            .into_iter()
            .any(|target| {
                if !self.model.is_custom_type_map(target) {
                    return self.adds_no_members(map, target);
                }

                self.has_all_members_of(target, map)
                    && self.find_member_pairs(map, target).into_iter().all(
                        |(member, declaration)| {
                            self.is_covered_from(
                                self.model.slot_type(member),
                                self.model.slot_type(declaration),
                                visited,
                            )
                        },
                    )
            })
    }

    /// Whether the declared type `target` has each member of `map`.
    fn has_all_members_of(&self, target: MapId, map: MapId) -> bool {
        self.model
            .isa_chain(&self.types, map)
            .into_iter()
            .all(|map| {
                self.model.map_with_entries(map).entries.keys().all(|key| {
                    !self
                        .model
                        .visible_entry_slots(&self.types, target, key.as_key_ref())
                        .is_empty()
                })
            })
    }

    /// Whether `map` is an instance of the class `target` without members of its own.
    fn adds_no_members(&self, map: MapId, target: MapId) -> bool {
        let chain = self.model.isa_chain(&self.types, map);

        chain.contains(&target)
            && chain
                .iter()
                .take_while(|&&map| map != target)
                .all(|&map| self.model.map_with_entries(map).entries.is_empty())
    }

    /// Whether the property `slot` keeps its declared type although `value` is assigned to it. A value of another kind
    /// shows that the declaration is wrong.
    pub(super) fn keeps_declared_type(&self, slot: SlotId, value: TypeId) -> bool {
        let Some(&declared) = self.declarations.property_types.get(&slot) else {
            return false;
        };

        self.is_strong(declared)
            && self.types.variants(value).all(|variant| {
                let kind = self.types.get(variant).base_type();

                kind.is_none()
                    || self
                        .types
                        .variants(declared)
                        .any(|variant| self.types.get(variant).base_type() == kind)
            })
            && self.is_covered(value, declared)
    }
}
