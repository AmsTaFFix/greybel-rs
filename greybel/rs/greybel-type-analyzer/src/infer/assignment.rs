use greybel_core::{NodeId, NodeKind, UnaryOp};
use greybel_symbols::names::{GLOBALS, LOCALS, OUTER};
use meta_utils::BaseType;

use super::Inference;
use super::constant::ConstantKey;
use crate::diagnostic::DiagnosticKind;
use crate::member_access::MemberAccess;
use crate::model::{KeyRef, MapId, MapOrigin, NameId, ScopeId, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

impl Inference<'_> {
    pub(crate) fn assign(&mut self, target: NodeId, value: TypeId, init: NodeId) {
        let ast = self.ast();

        match ast.kind(target) {
            NodeKind::Identifier(_) => self.assign_identifier(target, value),
            NodeKind::Member(member) => {
                let name = self.identifier_name(member.identifier).unwrap_or_default();
                let base = self.infer_value(member.base);
                let key = KeyRef::String(name);
                let scopes = self.scopes_for_type(base);

                if !scopes.is_empty() {
                    self.validate_native_override(member.identifier, name);

                    for scope in scopes {
                        let name = self
                            .identifier_name_id(member.identifier)
                            .unwrap_or_else(|| self.model.insert_name(name));
                        let slot = self.assign_scope_variable(scope, name);

                        self.assign_variable(member.identifier, slot, value);
                    }

                    if self.scope_for_type(base).is_some() {
                        let ty = self.lookup().member_type(base, key);

                        self.register_node_type(target, ty);

                        return;
                    }
                }

                self.validate_private_member(member.identifier, base, name);
                self.validate_readonly_member(member.identifier, base, name);
                self.validate_constant_entry(target);
                self.assign_entry(base, key, value);
                self.add_instance_entry(base, key, value);

                let name = self.identifier_name_id(member.identifier);

                self.assign_member(target, name, value, base);

                let slots = self.lookup().entry_slots(base, key);

                self.add_definition(member.identifier, &slots);
                self.bind_receiver(init, base);

                let ty = self.lookup().member_type(base, key);

                self.register_node_type(member.identifier, ty);
                self.register_node_type(target, ty);
            }
            NodeKind::Index(index) => {
                let base = self.infer_value(index.base);
                let scopes = self.scopes_for_type(base);

                if scopes.contains(&self.position.scope) {
                    self.flow.state.clear_all();
                } else if !scopes.is_empty() {
                    self.flow.add_unknown_assignment(
                        &self.program,
                        &self.model,
                        self.position.scope,
                    );
                }

                let key = match self.constant_keys(index.index) {
                    Some(keys) => {
                        self.infer_value(index.index);

                        let key_node = MemberAccess::strip_parentheses(ast, index.index);
                        let mut key_types = Vec::with_capacity(keys.len());

                        for key in keys {
                            if let ConstantKey::String(text) = &key {
                                let name = self.model.insert_name(text);

                                if !scopes.is_empty() {
                                    self.validate_native_override(index.index, text);

                                    for &scope in &scopes {
                                        let slot = self.assign_scope_variable(scope, name);

                                        self.assign_variable_value(key_node, slot, value);
                                    }
                                }

                                self.assign_member(target, Some(name), value, base);
                            }

                            self.assign_entry(base, key.as_key_ref(), value);
                            self.add_instance_entry(base, key.as_key_ref(), value);

                            let slots = self.lookup().entry_slots(base, key.as_key_ref());

                            self.add_definition(key_node, &slots);
                            key_types.push(match key {
                                ConstantKey::String(_) => TypeId::STRING,
                                ConstantKey::Number(_) => TypeId::NUMBER,
                            });
                        }

                        self.bind_receiver(init, base);

                        self.types.union_all(key_types)
                    }
                    None => {
                        let key = self.infer_value(index.index);

                        if self.has_members(base) {
                            self.assign_member(target, None, value, base);
                        }

                        self.assign_dynamic_entry(index.index, base, key, value);

                        key
                    }
                };

                self.assign_into_containers(index.base, base, key, value);
                self.register_node_type(target, value);
            }
            _ => {
                self.infer_value(target);
            }
        }
    }

    fn assign_identifier(&mut self, target: NodeId, value: TypeId) {
        let ast = self.ast();
        let NodeKind::Identifier(identifier) = ast.kind(target) else {
            unreachable!("identifier assignment targets are identifiers")
        };
        let name = ast.resolve(identifier.name);

        if matches!(name, GLOBALS | LOCALS) {
            self.report(
                DiagnosticKind::ScopeAssignment,
                target,
                format!("can't assign to {name}"),
            );

            return;
        }

        if name == OUTER {
            self.report(
                DiagnosticKind::OuterAssignment,
                target,
                "Assigning \"outer\" stores a local variable, but reading \"outer\" still gives the enclosing scope.".to_owned(),
            );
        }

        let slot = self
            .model
            .insert_variable_by_id(self.position.scope, self.atom_name(identifier.name));

        if let Some(&ty) = self.declarations.variable_types.get(&slot) {
            self.add_conformance(value, ty);
        }

        self.validate_native_override(target, name);
        self.flow.add_assignment(self.position.scope, slot);
        self.assign_variable(target, slot, value);
    }

    fn assign_scope_variable(&mut self, scope: ScopeId, name: NameId) -> SlotId {
        let slot = self.model.insert_variable_by_id(scope, name);

        self.flow.add_assignment(scope, slot);

        slot
    }

    pub(super) fn assign_variable(&mut self, node: NodeId, slot: SlotId, value: TypeId) {
        self.assign_variable_value(node, slot, value);

        let ty = if value == TypeId::UNKNOWN {
            self.model.slot_type(slot)
        } else {
            value
        };

        self.register_node_type(node, ty);
    }

    fn assign_variable_value(&mut self, node: NodeId, slot: SlotId, value: TypeId) {
        self.flow.state.clear_container_targets(slot);
        self.widen(slot, value);

        if value == TypeId::UNKNOWN {
            self.flow.state.clear(slot);
        } else {
            self.flow.state.assign(slot, value);
        }

        self.add_definition(node, &[slot]);
    }

    fn has_members(&self, ty: TypeId) -> bool {
        self.types.variants(ty).any(|variant| {
            matches!(
                self.types.get(variant),
                Type::Map { .. } | Type::Object(_) | Type::Class(_) | Type::Any | Type::Unknown
            )
        })
    }

    pub(super) fn bind_receiver(&mut self, init: NodeId, receiver: TypeId) {
        if let NodeKind::Function(_) = self.ast().kind(init) {
            let function = self.function_id(init);
            let slot = self.model.function(function).receiver_slot;
            let receiver = self.map_variants(receiver, Self::prototype_receiver);
            let receiver = self.receiver_with_instances(receiver);

            self.widen(slot, receiver);
        }
    }

    fn prototype_receiver(&mut self, variant: TypeId) -> TypeId {
        let Some(map) = self.types.object_map(variant) else {
            return variant;
        };
        let MapOrigin::Prototype(base) = self.model.map(map).origin else {
            return variant;
        };

        match base {
            BaseType::List => self.types.list(TypeId::ANY),
            BaseType::Map => self.types.map(TypeId::ANY, TypeId::ANY),
            BaseType::String => TypeId::STRING,
            BaseType::Number => TypeId::NUMBER,
            BaseType::Function => self.types.function(FunctionRef::Any),
            _ => variant,
        }
    }

    pub(super) fn custom_map_at(&mut self, node: NodeId, init: NodeId) -> Option<(Site, MapId)> {
        let is_map_creation = match self.ast().kind(init) {
            NodeKind::Map(_) => true,
            NodeKind::Unary(unary) => unary.operator == UnaryOp::New,
            _ => false,
        };

        if !is_map_creation {
            return None;
        }

        let named_type = self.custom_type_at(node)?;

        Some((self.position.site(init), self.types.object_map(named_type)?))
    }
}
