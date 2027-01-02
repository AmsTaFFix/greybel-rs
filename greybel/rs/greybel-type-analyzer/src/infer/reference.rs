use greybel_core::{Dialect, Keyword, NodeId, NodeKind};
use greybel_symbols::names::{GLOBALS, LOCALS, MODULE, OUTER, PARAMS, SCOPES, SELF, SUPER};
use greybel_symbols::types::{FUNC_REF, LIST, MAP, NUMBER, STRING};
use meta_utils::BaseType;

use super::Inference;
use super::call::Receiver;
use super::validation::MessagePart;
use crate::diagnostic::DiagnosticKind;
use crate::member_access::MemberAccess;
use crate::model::{FunctionId, KeyRef, MapOrigin, NameId, ScopeId, SlotList};
use crate::types::{Type, TypeId};

impl<'a> Inference<'a> {
    pub(crate) fn infer_reference(&mut self, node: NodeId) -> TypeId {
        self.infer_reference_with_receiver(node).0
    }

    pub(super) fn infer_reference_with_receiver(
        &mut self,
        node: NodeId,
    ) -> (TypeId, Option<Receiver>) {
        let ast = self.ast();
        let mut receiver = None;
        let ty = match ast.kind(node) {
            NodeKind::Identifier(identifier) => self.infer_identifier(
                node,
                self.atom_name(identifier.name),
                ast.resolve(identifier.name),
            ),
            NodeKind::Member(member) => {
                let mut optional_null = false;
                let name = self.identifier_name(member.identifier).unwrap_or_default();
                let base = self.infer_value(member.base);
                let ty = match self.scope_for_type(base) {
                    Some(scope) => {
                        let variable = self
                            .identifier_name_id(member.identifier)
                            .and_then(|name| self.model.variable_by_id(scope, name));

                        match variable {
                            Some(slot) => {
                                self.add_reference(member.identifier, &[slot]);

                                self.model.slot_type(slot)
                            }
                            None => {
                                receiver = Some(Receiver {
                                    node: member.base,
                                    ty: base,
                                });

                                self.lookup().member_type(base, KeyRef::String(name))
                            }
                        }
                    }
                    None => {
                        let optional =
                            member.optional || self.continues_optional_chain(member.base);

                        optional_null = optional && self.includes_null(base);

                        let base = self.optional_base(optional, base);

                        receiver = Some(Receiver {
                            node: member.base,
                            ty: base,
                        });

                        let key = KeyRef::String(name);
                        let slots = self.lookup().entry_slots(base, key);

                        if slots.is_empty() {
                            self.validate_member(
                                node,
                                member.identifier,
                                base,
                                KeyRef::String(name),
                            );
                            self.validate_value_member(member.identifier, base, name);
                        }

                        self.validate_private_member(member.identifier, base, name);
                        self.validate_optional_member(node, member.identifier, base, name);

                        self.add_reference(member.identifier, &slots);

                        self.add_builtin_references(member.identifier, base, name, &slots);

                        let ty = self.lookup().member_type(base, key);
                        let ty = self.with_undeclared_member(member.base, ty);

                        self.member_fact_type(node, ty, base)
                    }
                };
                let ty = self.optional_result(optional_null, ty);
                let method = match receiver {
                    Some(receiver) => self.method_type(ty, receiver.ty),
                    None => ty,
                };

                self.register_node_type(member.identifier, method);
                self.register_node_type(node, method);

                return (ty, receiver);
            }
            NodeKind::Index(index) => {
                let base = self.infer_value(index.base);
                let optional = index.optional || self.continues_optional_chain(index.base);
                let optional_null = optional && self.includes_null(base);
                let base = self.optional_base(optional, base);

                receiver = Some(Receiver {
                    node: index.base,
                    ty: base,
                });
                self.validate_index(node, base);

                let ty = match self.constant_key(index.index) {
                    Some(key) => {
                        self.infer_constant_index(node, index.index, base, key.as_key_ref())
                    }
                    None => {
                        let key = self.infer_value(index.index);

                        self.index_type(base, None, key)
                    }
                };

                self.optional_result(optional_null, ty)
            }
            NodeKind::Parenthesis(parenthesis) => {
                return self.infer_reference_with_receiver(parenthesis.expression);
            }
            _ => return (self.infer_expression(node), None),
        };

        self.register_node_type(node, ty);

        (ty, receiver)
    }

    fn infer_constant_index(
        &mut self,
        node: NodeId,
        key_node: NodeId,
        base: TypeId,
        key: KeyRef<'_>,
    ) -> TypeId {
        self.infer_value(key_node);
        self.validate_member(node, key_node, base, key);

        self.add_key_reference(key_node, base, key);

        let ty = self.index_type(base, Some(key), TypeId::UNKNOWN);

        self.member_fact_type(node, ty, base)
    }

    pub(super) fn add_key_reference(&mut self, key_node: NodeId, base: TypeId, key: KeyRef<'_>) {
        let key_node = MemberAccess::strip_parentheses(self.ast(), key_node);

        if matches!(self.ast().kind(key_node), NodeKind::Literal(_)) {
            let slots = self.lookup().entry_slots(base, key);

            self.add_reference(key_node, &slots);
        }
    }

    pub(super) fn infer_identifier(&mut self, node: NodeId, name_id: NameId, name: &str) -> TypeId {
        if SCOPES.contains(&name) {
            return self
                .builtin_type(name)
                .expect("scope names have built-in types");
        }

        if let Some(slot) = self.resolve_variable(name_id) {
            self.add_reference(node, &[slot]);

            if self.model.is_global_variable(name_id, slot)
                && let Some(message) = self.describe_module_global_read(name_id, name)
            {
                self.report(DiagnosticKind::ModuleGlobalRead, node, message);
            }

            return self.narrowed_type(slot);
        }

        if let Some(ty) = self.builtin_type(name) {
            return ty;
        }

        if let Some(ty) = self.lookup().general_function_type(name) {
            return ty;
        }

        let later_variable = self
            .model
            .visible_variables(self.position.scope, name_id)
            .next();

        if let Some(slot) = later_variable {
            self.add_reference(node, &[slot]);
            self.report(
                DiagnosticKind::UseBeforeDefinition,
                node,
                format!("\"{name}\" is used before it is assigned."),
            );

            return self.model.slot_type(slot);
        }

        let dynamic_scopes: Vec<(ScopeId, TypeId)> = self
            .model
            .visible_scopes(self.position.scope)
            .filter_map(|scope| Some((scope, self.dynamic_scope_value(scope)?)))
            .collect();

        if !dynamic_scopes.is_empty() {
            let ty = self
                .types
                .union_all(dynamic_scopes.iter().map(|&(_, ty)| ty));

            self.report_dynamic_reference(node, name, dynamic_scopes[0].0, ty);

            return ty;
        }

        if let Some(message) = self.describe_unreachable_local(name_id, name) {
            self.report(DiagnosticKind::UnreachableLocal, node, message);

            return TypeId::UNKNOWN;
        }

        if let Some(message) = self.describe_module_top_level_read(name_id, name) {
            self.report(DiagnosticKind::ModuleTopLevelRead, node, message);

            return TypeId::UNKNOWN;
        }

        let message = if self.program.api.class_name(name).is_some() {
            format!(
                "\"{name}\" is a type, not a value: it can't be extended or created with \"new\"."
            )
        } else {
            format!("Cannot find \"{name}\".")
        };

        self.report(DiagnosticKind::UnresolvedReference, node, message);

        TypeId::UNKNOWN
    }

    /// Grey Hack resolves function locals, the defining function's locals and globals; other outer locals fail.
    fn describe_unreachable_local(&self, name_id: NameId, name: &str) -> Option<String> {
        let function = self
            .model
            .unreachable_scopes(self.position.scope)
            .find(|&function| {
                self.model
                    .variable_by_id(ScopeId::Function(function), name_id)
                    .is_some()
            })?;
        let function_name = self.describe_function(function);

        Some(format!(
            "\"{name}\" is a local of \"{function_name}\"; a function sees its own locals, the locals of the function that defined it and globals."
        ))
    }

    fn describe_module_top_level_read(&self, name_id: NameId, name: &str) -> Option<String> {
        let (parent_name, module_function_name) = self.describe_module_read(name_id)?;

        Some(format!(
            "\"{name}\" is a top-level name of this module; Greybel wraps every imported module in a function, so a function nested inside \"{parent_name}\" only sees its own locals, the locals of \"{parent_name}\" and globals. Read \"{name}\" in \"{module_function_name}\" and pass it on, or assign it to globals (globals.{name} = {name})."
        ))
    }

    fn describe_module_global_read(&self, name_id: NameId, name: &str) -> Option<String> {
        let (parent_name, module_function_name) = self.describe_module_read(name_id)?;

        Some(format!(
            "\"{name}\" is a top-level name of this module, but here it reads the global \"{name}\" of the entry file; Greybel wraps every imported module in a function, so a function nested inside \"{parent_name}\" only sees its own locals, the locals of \"{parent_name}\" and globals. It breaks when the entry file no longer assigns \"{name}\" or assigns something else to it. Read \"{name}\" in \"{module_function_name}\" and pass it on, or assign it to globals (globals.{name} = {name})."
        ))
    }

    fn describe_module_read(&self, name_id: NameId) -> Option<(String, String)> {
        let (module_function, module) = self.model.module_function(self.position.scope)?;
        let parent_scope = self.model.outer_scope(self.position.scope);
        let ScopeId::Function(parent_function) = parent_scope else {
            return None;
        };

        if parent_scope == module || self.model.variable_by_id(module, name_id).is_none() {
            return None;
        }

        Some((
            self.describe_function(parent_function),
            self.describe_function(module_function),
        ))
    }

    fn describe_function(&self, function: FunctionId) -> String {
        let site = self.model.function(function).site;

        if site.document == self.position.document {
            self.function_name(site.node)
        } else {
            Keyword::Function.as_str().to_owned()
        }
    }

    fn add_builtin_references(&mut self, node: NodeId, base: TypeId, name: &str, slots: &SlotList) {
        if slots.is_empty() && self.position.context.current.is_none() {
            return;
        }

        for type_name in self.find_builtin_types(base, name) {
            self.references
                .add_builtin(self.position.site(node), type_name);
        }
    }

    fn find_builtin_types(&mut self, base: TypeId, name: &str) -> Vec<&'static str> {
        let variants: Vec<TypeId> = self.types.variants(base).collect();
        let mut type_names = Vec::new();

        for variant in variants {
            let type_name = match *self.types.get(variant) {
                Type::Object(map) => {
                    let is_entry = !self
                        .model
                        .visible_entry_slots(&self.types, map, KeyRef::String(name))
                        .is_empty();

                    match self.model.map(map).origin {
                        _ if is_entry => continue,
                        MapOrigin::Prototype(base) => base.as_str(),
                        MapOrigin::Singleton(_) => continue,
                        _ => BaseType::Map.as_str(),
                    }
                }
                Type::Class(class) => class,
                Type::Map { .. } => BaseType::Map.as_str(),
                ref other => match other.base_type() {
                    Some(base) => base.as_str(),
                    None => continue,
                },
            };

            if !type_names.contains(&type_name) && self.lookup().has_api_member(type_name, name) {
                type_names.push(type_name);
            }
        }

        type_names
    }

    pub(super) fn builtin_type(&mut self, name: &str) -> Option<TypeId> {
        let base = match name {
            STRING => Some(BaseType::String),
            NUMBER => Some(BaseType::Number),
            LIST => Some(BaseType::List),
            MAP => Some(BaseType::Map),
            FUNC_REF => Some(BaseType::Function),
            _ => None,
        };

        if let Some(base) = base {
            let map = self.model.insert_map(MapOrigin::Prototype(base));

            return Some(self.object_type(map));
        }

        let dialect = self.program.api.dialect();

        Some(match name {
            SELF => self.receiver_type(),
            SUPER => {
                let receiver = self.receiver_type();

                self.parents(receiver)
            }
            GLOBALS => self.scope_map_type(ScopeId::Global),
            LOCALS => self.scope_map_type(self.position.scope),
            OUTER => {
                let outer = self.model.outer_scope(self.position.scope);

                self.scope_map_type(outer)
            }
            PARAMS if dialect == Dialect::GreyScript => self.types.list(TypeId::STRING),
            MODULE if dialect != Dialect::MiniScript => {
                let map = self
                    .model
                    .insert_map(MapOrigin::Module(self.position.document));

                self.object_type(map)
            }
            _ => return None,
        })
    }

    pub(super) fn receiver_type(&self) -> TypeId {
        match self.position.scope {
            ScopeId::Function(function) => self
                .model
                .slot_type(self.model.function(function).receiver_slot),
            ScopeId::Global => TypeId::UNKNOWN,
        }
    }

    pub(super) fn scope_map_type(&mut self, scope: ScopeId) -> TypeId {
        let map = self.model.insert_map(MapOrigin::Scope(scope));

        self.object_type(map)
    }

    pub(super) fn scope_for_type(&self, ty: TypeId) -> Option<ScopeId> {
        let map = self.types.object_map(ty)?;

        match self.model.map(map).origin {
            MapOrigin::Scope(scope) => Some(scope),
            _ => None,
        }
    }

    fn report_dynamic_reference(&mut self, node: NodeId, name: &str, scope: ScopeId, ty: TypeId) {
        let Some(site) = self
            .model
            .map_of(MapOrigin::Scope(scope))
            .and_then(|map| self.model.map(map).dynamic_write)
        else {
            return;
        };
        let document = &self.program.document(site.document);
        let line = document
            .ast
            .lines()
            .line(document.ast.span(site.node).start);
        let scope_name = match scope {
            ScopeId::Global => "globals",
            ScopeId::Function(_) => "the function's locals",
        };
        let message = vec![
            MessagePart::Text(format!(
                "\"{name}\" is not assigned anywhere; it can only be an entry written under a computed key into \
                     {scope_name} at {}:{line}, of type ",
                document.uri.label()
            )),
            MessagePart::Type(ty),
            MessagePart::Text(".".into()),
        ];

        self.defer_diagnostic(DiagnosticKind::DynamicReference, node, message);
    }

    fn dynamic_scope_value(&self, scope: ScopeId) -> Option<TypeId> {
        let map = self.model.map_of(MapOrigin::Scope(scope))?;
        let data = self.model.map(map);
        let value = self.model.known_slot_type(data.dynamic_value)?;
        let key = self.model.slot_type(data.dynamic_key);
        let has_string = self.types.variants(key).any(|variant| {
            matches!(
                self.types.get(self.types.without_literal(variant)),
                Type::String | Type::Any | Type::Unknown
            )
        });

        has_string.then_some(value)
    }

    pub(super) fn scopes_for_type(&self, ty: TypeId) -> Vec<ScopeId> {
        self.types
            .object_maps(ty)
            .filter_map(|map| match self.model.map(map).origin {
                MapOrigin::Scope(scope) => Some(scope),
                _ => None,
            })
            .collect()
    }

    pub(super) fn index_type(
        &mut self,
        base: TypeId,
        key: Option<KeyRef<'_>>,
        key_type: TypeId,
    ) -> TypeId {
        let base = self.types.erase_type_parameters(base);

        self.map_variants(base, |this, variant| {
            this.index_variant_type(variant, key, key_type)
        })
    }

    pub(super) fn index_variant_type(
        &mut self,
        variant: TypeId,
        key: Option<KeyRef<'_>>,
        key_type: TypeId,
    ) -> TypeId {
        match *self.types.get(self.types.without_literal(variant)) {
            Type::List(item) => item,
            Type::String => TypeId::STRING,
            Type::Map { value, .. } => value,
            Type::Any => TypeId::ANY,
            Type::Object(map) => match key {
                Some(key) => {
                    let ty = self.lookup().member_type(variant, key);

                    if ty == TypeId::UNKNOWN
                        && matches!(self.model.map(map).origin, MapOrigin::Scope(_))
                    {
                        TypeId::ANY
                    } else {
                        ty
                    }
                }
                None if matches!(self.model.map(map).origin, MapOrigin::Scope(_)) => TypeId::ANY,
                None => self.entry_values_for_key(map, key_type),
            },
            Type::Class(_) => match key {
                Some(key) => self.lookup().member_type(variant, key),
                None => TypeId::ANY,
            },
            _ => TypeId::UNKNOWN,
        }
    }

    pub(super) fn continues_optional_chain(&self, base: NodeId) -> bool {
        let ast = self.ast();
        let mut current = base;

        loop {
            let (link_base, optional) = match ast.kind(current) {
                NodeKind::Member(member) => (member.base, member.optional),
                NodeKind::Index(index) => (index.base, index.optional),
                NodeKind::Slice(slice) => (slice.base, slice.optional),
                NodeKind::Call(call) => (call.base, call.optional),
                _ => return false,
            };

            if optional {
                return true;
            }

            current = link_base;
        }
    }

    fn optional_base(&mut self, optional: bool, base: TypeId) -> TypeId {
        if optional {
            self.without_null(base)
        } else {
            base
        }
    }

    fn optional_result(&mut self, optional_null: bool, ty: TypeId) -> TypeId {
        if optional_null {
            return self.types.union(ty, TypeId::NULL);
        }

        ty
    }
}
