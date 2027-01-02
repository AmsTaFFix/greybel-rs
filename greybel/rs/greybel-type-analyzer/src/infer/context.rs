use std::mem;

use greybel_core::{Ast, IdentifierKind, MAX_NODE_DEPTH, Node, NodeId, NodeKind, Visitor};
use greybel_symbols::names::{LOCALS, OUTER, SELF, SUPER};

use super::Inference;
use super::call::CallSite;
use crate::analysis::ReferenceTable;
use crate::api::Api;
use crate::model::{CallContext, CallContextId, FunctionId, KeyRef, Parameter, ScopeId, Site};
use crate::types::{FunctionRef, Type, TypeId};

const MAX_CONTEXTS_PER_FUNCTION: usize = 8;
const MAX_CONTEXT_DEPTH: usize = 8;
const MAX_CONTEXT_HEIGHT: usize = MAX_NODE_DEPTH / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Binding {
    Receiver,
    Parameter(usize),
}

impl Binding {
    fn from_node(ast: &Ast, parameters: &[Parameter], node: NodeId) -> Option<Self> {
        let NodeKind::Identifier(identifier) = ast.kind(node) else {
            return None;
        };
        let name = ast.resolve(identifier.name);

        match parameters
            .iter()
            .position(|parameter| parameter.name == name)
        {
            Some(0) | None if name == SELF => Some(Self::Receiver),
            Some(position) => Some(Self::Parameter(position)),
            None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BindingSet {
    receiver: bool,
    parameters: u64,
}

impl BindingSet {
    const ALL_PARAMETERS: u64 = u64::MAX;

    fn is_empty(self) -> bool {
        !self.receiver && self.parameters == 0
    }

    pub(crate) fn contains(self, binding: Binding) -> bool {
        match binding {
            Binding::Receiver => self.receiver,
            Binding::Parameter(position) => {
                position >= 64 || self.parameters & (1 << position) != 0
            }
        }
    }

    pub(crate) fn insert(&mut self, binding: Binding) {
        match binding {
            Binding::Receiver => self.receiver = true,
            Binding::Parameter(position) if position < 64 => self.parameters |= 1 << position,
            Binding::Parameter(_) => {}
        }
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.parameters |= other.parameters;
        self.receiver |= other.receiver;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BindingUse {
    pub reads: BindingSet,
    pub assignments: BindingSet,
    pub additions: BindingSet,
    pub has_scope_access: bool,
}

impl BindingUse {
    pub(crate) fn search(ast: &Ast, api: Api, parameters: &[Parameter], body: &[NodeId]) -> Self {
        let mut search = BindingSearch {
            ast,
            api,
            parameters,
            uses: Self::default(),
        };

        for &statement in body {
            ast.walk(statement, &mut search);
        }

        search.uses
    }
}

struct BindingSearch<'a> {
    ast: &'a Ast,
    api: Api,
    parameters: &'a [Parameter],
    uses: BindingUse,
}

impl BindingSearch<'_> {
    fn add_change(&mut self, node: NodeId) {
        if let Some(binding) = Binding::from_node(self.ast, self.parameters, node) {
            self.uses.additions.insert(binding);
        }
    }

    fn add_read(&mut self, name: &str) {
        if name == SELF || name == SUPER {
            self.uses.reads.receiver = true;
        }

        if name == LOCALS || name == OUTER {
            self.uses.has_scope_access = true;
        }

        if name == LOCALS {
            self.uses.reads.parameters = BindingSet::ALL_PARAMETERS;
        } else if let Some(position) =
            self.parameters.iter().take(64).position(|parameter| {
                parameter.name == name || name == SUPER && parameter.name == SELF
            })
        {
            self.uses.reads.parameters |= 1 << position;
        }
    }
}

impl Visitor for BindingSearch<'_> {
    fn enter(&mut self, _id: NodeId, node: &Node) -> bool {
        match &node.kind {
            NodeKind::Identifier(identifier) if identifier.kind != IdentifierKind::Argument => {
                self.add_read(self.ast.resolve(identifier.name));
            }
            NodeKind::Assignment(assignment) => match self.ast.kind(assignment.variable) {
                NodeKind::Index(index) => self.add_change(index.base),
                NodeKind::Member(member) => self.add_change(member.base),
                _ => {
                    if let Some(binding) =
                        Binding::from_node(self.ast, self.parameters, assignment.variable)
                    {
                        self.uses.assignments.insert(binding);
                    }
                }
            },
            NodeKind::For(statement) => {
                if let Some(binding) =
                    Binding::from_node(self.ast, self.parameters, statement.variable)
                {
                    self.uses.assignments.insert(binding);
                }
            }
            NodeKind::Call(call) => match self.ast.kind(call.base) {
                NodeKind::Member(member) => {
                    if let NodeKind::Identifier(name) = self.ast.kind(member.identifier)
                        && self.api.adds_to_container(self.ast.resolve(name.name))
                    {
                        self.add_change(member.base);
                    }
                }
                NodeKind::Identifier(identifier)
                    if self.api.adds_to_argument(self.ast.resolve(identifier.name)) =>
                {
                    if let Some(&first) = self.ast.list(call.arguments).first() {
                        self.add_change(first);
                    }
                }
                _ => {}
            },
            _ => {}
        }

        true
    }
}

struct MemberReadSearch<'a> {
    ast: &'a Ast,
    parameters: &'a [Parameter],
    reads: Vec<(NodeId, Binding)>,
}

impl Visitor for MemberReadSearch<'_> {
    fn enter(&mut self, _id: NodeId, node: &Node) -> bool {
        if let NodeKind::Member(member) = &node.kind
            && let Some(binding) = Binding::from_node(self.ast, self.parameters, member.base)
        {
            self.reads.push((member.identifier, binding));
        }

        !matches!(node.kind, NodeKind::Function(_))
    }
}

impl Inference<'_> {
    pub(super) fn context_call(
        &mut self,
        function: FunctionId,
        site: &CallSite<'_>,
    ) -> Option<(TypeId, Option<FunctionId>)> {
        let call = self.call_context_of(function, site)?;

        if call.has_unknown() {
            return Some((TypeId::UNKNOWN, None));
        }

        let site = self.model.function(function).site;
        let height = self.program.ast(site.document).nodes().depth(site.node);
        let inferrable = self.position.context.depth < MAX_CONTEXT_DEPTH
            && self.position.context.height + height <= MAX_CONTEXT_HEIGHT;
        let key = self.context_key(&call);
        let id = match self.model.call_context_id(&key) {
            Some(id) => id,
            None if inferrable
                && self.model.call_context_count(function) < MAX_CONTEXTS_PER_FUNCTION =>
            {
                self.add_call_context(key)
            }
            None => {
                self.add_member_references(&call);

                return None;
            }
        };

        if let Some(call) = self.with_annotated_arguments(&call) {
            self.add_member_references(&call);
        }

        self.bind_arguments(id, &call);
        if inferrable
            && !self.is_settled(self.context_function(id))
            && self.pass.visits.contexts.insert(id)
        {
            self.position.context.height += height;
            self.infer_call_context(id);
            self.position.context.height -= height;
        }

        let context_function = self.context_function(id);
        let returns = self
            .model
            .slot_type(self.model.function(context_function).return_slot);

        Some((returns, Some(context_function)))
    }

    /// `call` with the arguments that keep their written type in the body of the function.
    fn with_annotated_arguments(&self, call: &CallContext) -> Option<CallContext> {
        let data = self.model.function(call.function);

        data.doc.as_ref()?;

        let arguments = || {
            data.parameters
                .iter()
                .zip(&call.arguments)
                .map(|(parameter, &argument)| {
                    argument.filter(|&argument| {
                        self.types.object_maps(argument).next().is_some()
                            && data.has_written_type(parameter)
                    })
                })
        };

        arguments().flatten().next()?;

        Some(CallContext {
            function: call.function,
            receiver: None,
            arguments: arguments().collect(),
        })
    }

    /// Adds the references of a call that the body, which isn't inferred for its types, doesn't have: the members that it
    /// reads on bindings (`self` or parameters) not reassigned in the body.
    pub(super) fn add_member_references(&mut self, call: &CallContext) {
        let uses = self
            .flow
            .binding_use(&self.program, &self.model, call.function);
        let data = self.model.function(call.function);
        let site = data.site;
        let ast = self.program.ast(site.document);
        let NodeKind::Function(declaration) = ast.kind(site.node) else {
            return;
        };
        let mut search = MemberReadSearch {
            ast,
            parameters: &data.parameters,
            reads: Vec::new(),
        };

        for &statement in ast.list(declaration.body) {
            ast.walk(statement, &mut search);
        }

        let reads: Vec<(NodeId, TypeId)> = search
            .reads
            .into_iter()
            .filter(|&(_, binding)| !uses.assignments.contains(binding))
            .filter_map(|(member, binding)| {
                let ty = match binding {
                    Binding::Receiver => call.receiver,
                    Binding::Parameter(position) => call.arguments.get(position).copied()?,
                };

                Some((member, ty?))
            })
            .collect();

        for (node, ty) in reads {
            let Some(name) = ast.name(node) else {
                continue;
            };
            let slots = self.lookup().entry_slots(ty, KeyRef::String(name));

            self.references.add_reference(
                Site {
                    document: site.document,
                    node,
                },
                &slots,
            );
        }
    }

    fn call_context_of(
        &mut self,
        function: FunctionId,
        site: &CallSite<'_>,
    ) -> Option<CallContext> {
        let data = self.model.function(function);
        let returns = self.model.slot_type(data.return_slot);
        let has_fixed_returns =
            returns == TypeId::NULL || data.doc.as_ref().is_some_and(|doc| doc.returns.is_some());
        let uses = self.flow.binding_use(&self.program, &self.model, function);
        let changes = self.site_dependent_changes(function, uses, site);
        let has_site_dependent_changes = !changes.is_empty();

        if has_fixed_returns && !has_site_dependent_changes {
            return None;
        }

        let data = self.model.function(function);
        let receiver = site
            .receiver
            .filter(|_| site.method)
            .map(|receiver| receiver.ty);
        let self_parameter = data
            .parameters
            .first()
            .is_some_and(|first| first.name == SELF);
        let mut argument_iter = site.arguments.iter().copied();
        let mut has_non_any_argument = false;
        let arguments = (0..data.parameters.len())
            .map(|position| {
                let argument = if position == 0 && self_parameter && site.method {
                    receiver
                } else {
                    argument_iter.next()
                };

                if !uses.reads.contains(Binding::Parameter(position)) {
                    return None;
                }

                has_non_any_argument |= argument != Some(TypeId::ANY);

                argument
            })
            .collect();
        let call = CallContext {
            function,
            receiver: receiver.filter(|_| uses.reads.contains(Binding::Receiver)),
            arguments,
        };
        let own_receiver = self.without_instance_maps(self.model.slot_type(data.receiver_slot));

        if !changes.contains(Binding::Receiver) && self.is_trusted(function) {
            self.add_member_references(&call);

            return None;
        }

        let has_different_receiver = call
            .self_type(self_parameter)
            .is_some_and(|bound| bound != own_receiver);
        let has_dependent_returns = !has_fixed_returns
            && self.types.contains(returns, &|shape| {
                matches!(
                    shape,
                    Type::Any | Type::Object(_) | Type::Function(FunctionRef::Body(_))
                )
            });

        (has_different_receiver
            || (has_dependent_returns || has_site_dependent_changes) && has_non_any_argument)
            .then_some(call)
    }

    /// The receiver and the parameters that `function` adds to, as far as `site` passes a container there.
    fn site_dependent_changes(
        &self,
        function: FunctionId,
        uses: BindingUse,
        site: &CallSite<'_>,
    ) -> BindingSet {
        let additions = self.additions(function, uses);
        let data = self.model.function(function);
        let is_container = |shape: &Type| matches!(shape, Type::List(_) | Type::Map { .. });
        let is_parameter_container =
            |shape: &Type| is_container(shape) || matches!(shape, Type::Object(_));

        let self_parameter = data
            .parameters
            .first()
            .is_some_and(|first| first.name == SELF);

        let mut changes = BindingSet::default();

        for position in 0..=data.parameters.len() {
            let binding = match position.checked_sub(1) {
                None => Binding::Receiver,
                Some(position) => Binding::Parameter(position),
            };
            let is_receiver = match binding {
                Binding::Receiver => true,
                Binding::Parameter(position) => position == 0 && self_parameter,
            };

            if additions.contains(binding)
                && !uses.assignments.contains(binding)
                && self
                    .binding_argument(function, binding, site)
                    .is_some_and(|(_, ty)| {
                        if is_receiver {
                            self.types.contains(ty, &is_container)
                        } else {
                            self.types.contains(ty, &is_parameter_container)
                        }
                    })
            {
                changes.insert(if is_receiver {
                    Binding::Receiver
                } else {
                    binding
                });
            }
        }

        changes
    }

    pub(super) fn binding_argument(
        &self,
        function: FunctionId,
        binding: Binding,
        site: &CallSite<'_>,
    ) -> Option<(NodeId, TypeId)> {
        let data = self.model.function(function);
        let self_parameter = data
            .parameters
            .first()
            .is_some_and(|first| first.name == SELF);
        let receiver = || {
            site.receiver
                .filter(|_| site.method)
                .map(|receiver| (receiver.node, receiver.ty))
        };
        let argument = |index: usize| {
            Some((
                *site.argument_nodes.get(index)?,
                *site.arguments.get(index)?,
            ))
        };

        match binding {
            Binding::Receiver => receiver(),
            Binding::Parameter(0) if self_parameter && site.method => receiver(),
            Binding::Parameter(position) if self_parameter && site.method => argument(position - 1),
            Binding::Parameter(position) => argument(position),
        }
    }

    fn context_key(&mut self, call: &CallContext) -> CallContext {
        CallContext {
            function: call.function,
            receiver: call
                .receiver
                .map(|receiver| self.context_key_type(receiver)),
            arguments: call
                .arguments
                .iter()
                .map(|argument| argument.map(|argument| self.context_key_type(argument)))
                .collect(),
        }
    }

    fn context_key_type(&mut self, ty: TypeId) -> TypeId {
        let ty = self.creation_site_type(ty);
        let present: Vec<TypeId> = self
            .types
            .variants(ty)
            .filter(|&variant| variant != TypeId::NULL)
            .collect();

        if present.is_empty() {
            ty
        } else {
            self.types.union_all(present)
        }
    }

    fn creation_site_type(&mut self, ty: TypeId) -> TypeId {
        let is_object = |shape: &Type| matches!(shape, Type::Object(_));

        if !self.types.contains(ty, &is_object) {
            return ty;
        }

        match self.types.get(ty).clone() {
            Type::Object(map) => {
                let data = self.model.map(map);

                if data.context.is_none() {
                    return ty;
                }

                let site_map = self.model.insert_map(data.origin);

                self.object_type(site_map)
            }
            Type::List(item) => {
                let item = self.creation_site_type(item);

                self.types.list(item)
            }
            Type::Map { key, value } => {
                let (key, value) = (self.creation_site_type(key), self.creation_site_type(value));

                self.types.map(key, value)
            }
            Type::Union(variants) => {
                let variants: Vec<TypeId> = variants
                    .iter()
                    .map(|&variant| self.creation_site_type(variant))
                    .collect();

                self.types.union_all(variants)
            }
            _ => ty,
        }
    }

    fn add_call_context(&mut self, key: CallContext) -> CallContextId {
        let callee = self.model.function(key.function).clone();
        let id = self.model.add_call_context(key);
        let context_function = self
            .model
            .add_function(callee.site, callee.outer_scope, Some(id));
        let scope = ScopeId::Function(context_function);
        let parameters = callee
            .parameters
            .iter()
            .map(|parameter| Parameter {
                slot: self.model.insert_variable(scope, &parameter.name),
                ..parameter.clone()
            })
            .collect();
        let data = self.model.function_mut(context_function);

        data.parameters = parameters;
        data.doc = callee.doc;

        let current = mem::replace(&mut self.position.document, callee.site.document);

        self.declare_variables(scope, callee.site.node);
        self.position.document = current;

        id
    }

    fn bind_arguments(&mut self, id: CallContextId, call: &CallContext) {
        let callee = self.model.function(call.function);
        let receiver = call
            .receiver
            .unwrap_or_else(|| self.model.slot_type(callee.receiver_slot));
        let context_function = self.model.function(self.context_function(id));
        let receiver_slot = context_function.receiver_slot;
        let bound_arguments: Vec<_> = context_function
            .parameters
            .iter()
            .zip(&call.arguments)
            .filter_map(|(parameter, &argument)| {
                let argument = argument.filter(|_| !context_function.has_written_type(parameter));

                Some((parameter.slot, argument?))
            })
            .collect();

        self.widen(receiver_slot, receiver);
        for (slot, argument) in bound_arguments {
            self.widen(slot, argument);
        }
    }

    fn context_function(&self, id: CallContextId) -> FunctionId {
        let site = self
            .model
            .function(self.model.call_context(id).function)
            .site;

        self.model
            .function_in_context(site, Some(id))
            .expect("added with its call context")
    }

    pub(super) fn infer_call_context(&mut self, id: CallContextId) {
        let site = self
            .model
            .function(self.model.call_context(id).function)
            .site;
        let references = self
            .position
            .context
            .spare_references
            .pop()
            .unwrap_or_else(|| {
                ReferenceTable::new(
                    self.program
                        .documents
                        .iter()
                        .map(|document| document.ast.nodes().len()),
                )
            });
        let outside_references = mem::replace(&mut self.references, references);
        let caller = self.position.enter_call_context(id, site.document);

        let previous_unit = self.position.unit;

        self.enter_unit(Some(self.context_function(id)));
        self.infer_function_body(site.node);
        self.set_unit(previous_unit);

        self.position.exit_call_context(caller);

        let mut references = mem::replace(&mut self.references, outside_references);

        self.references.append(&references);
        references.clear();
        self.position.context.spare_references.push(references);
    }
}
