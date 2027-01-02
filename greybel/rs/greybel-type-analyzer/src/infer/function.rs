use std::mem;

use greybel_core::ast::NodeFieldContainer;
use greybel_core::{NodeId, NodeKind};
use greybel_symbols::annotations::Tag;
use greybel_symbols::names::SELF;

use super::Inference;
use super::pass::Unit;
use crate::annotation::TypeExpr;
use crate::model::{FunctionId, ScopeId, SlotId};
use crate::types::TypeId;

impl Inference<'_> {
    pub(crate) fn infer_function_body(&mut self, node: NodeId) -> FunctionId {
        let ast = self.ast();
        let function = self.function_id(node);
        let NodeKind::Function(declaration) = ast.kind(node) else {
            unreachable!("functions are function nodes")
        };
        let previous = mem::replace(&mut self.position.scope, ScopeId::Function(function));
        let previous_unit = self.enter_function_unit(function);
        let outer_body = self.flow.enter_body();

        self.flow
            .begin_side_effect(Some(ScopeId::Function(function)));

        let data = self.model.function(function);
        let (receiver, returns) = (data.receiver_slot, data.return_slot);
        let doc = data.doc.clone();
        let parameters: Vec<_> = data
            .parameters
            .iter()
            .map(|parameter| {
                let annotation = doc.as_ref().and_then(|doc| {
                    doc.params
                        .iter()
                        .position(|param| param.name == parameter.name)
                });

                (
                    parameter.node,
                    parameter.slot,
                    parameter.name == SELF,
                    annotation,
                )
            })
            .collect();
        let arguments = self.model.bound_arguments(function).map(<[_]>::to_vec);
        let depth = self.position.type_parameters.len();
        let parameter_slots: Vec<SlotId> = parameters.iter().map(|&(_, slot, ..)| slot).collect();

        self.flow
            .unassign_variables(&self.model, ScopeId::Function(function), &parameter_slots);

        if let Some(doc) = &doc {
            let templates = self.template_parameters(&doc.templates);

            self.position.type_parameters.extend(templates);
        }

        for (position, (parameter, slot, is_self, annotation)) in parameters.into_iter().enumerate()
        {
            let argument = arguments
                .as_ref()
                .and_then(|arguments| arguments.get(position).copied().flatten());
            let inferred_type = match (argument, ast.kind(parameter)) {
                (Some(_), _) => self.model.slot_type(slot),
                (None, NodeKind::Assignment(assignment)) => self.infer_value(assignment.init),
                (None, _) if position == 0 && is_self => self.model.slot_type(receiver),
                (None, _) if arguments.is_some() => TypeId::NULL,
                (None, _) => TypeId::ANY,
            };
            let annotation_type = annotation
                .and_then(|index| doc.as_ref()?.params[index].ty.as_ref())
                .map(|annotation_type| self.resolve_signature_type(annotation_type));
            let value = match annotation_type {
                Some(annotation_type) if annotation_type != TypeId::UNKNOWN => {
                    if let NodeKind::Assignment(assignment) = ast.kind(parameter)
                        && let Some(name) = self.identifier_name(assignment.variable)
                    {
                        self.validate_against_annotation(
                            parameter,
                            Tag::Param,
                            name,
                            annotation_type,
                            inferred_type,
                        );
                    }

                    self.add_conformance(inferred_type, annotation_type);
                    self.declarations
                        .variable_types
                        .insert(slot, annotation_type);

                    annotation_type
                }
                _ => self.with_contract_type(function, slot, inferred_type),
            };

            self.widen(slot, value);

            let ty = self.model.slot_type(slot);
            let variable = match ast.kind(parameter) {
                NodeKind::Assignment(assignment) => assignment.variable,
                _ => parameter,
            };

            self.add_definition(variable, &[slot]);
            if let NodeKind::Assignment(assignment) = ast.kind(parameter) {
                self.register_node_type(assignment.variable, ty);
            }

            self.register_node_type(parameter, ty);
        }

        self.infer_block(ast.list(declaration.body));

        self.infer_return_type(
            function,
            node,
            returns,
            doc.as_ref().and_then(|doc| doc.returns.as_ref()),
        );
        self.position.type_parameters.truncate(depth);
        self.end_function_side_effect(self.model.function(function).site);
        self.flow.exit_body(outer_body);
        self.position.scope = previous;
        self.set_unit(previous_unit);

        function
    }

    /// Whether `function` lies directly below the top level of a file.
    pub(super) fn is_unit(&self, function: FunctionId) -> bool {
        let data = self.model.function(function);

        data.context.is_none()
            && match data.outer_scope {
                ScopeId::Function(outer) => self.model.is_module_scope(outer),
                ScopeId::Global => true,
            }
    }

    /// Returns the unit before.
    fn enter_function_unit(&mut self, function: FunctionId) -> Unit {
        let previous = self.position.unit;

        if self.is_unit(function) {
            self.enter_unit(Some(function));
        }

        previous
    }

    pub(super) fn enter_unit(&mut self, unit: Unit) {
        let time = self.model.change_count();

        self.pass.visits.units.insert(unit, time);
        self.set_unit(unit);
    }

    /// Returns to `unit`, which was entered before.
    pub(super) fn set_unit(&mut self, unit: Unit) {
        self.position.unit = unit;
        self.model.set_reader(unit);
    }

    fn infer_return_type(
        &mut self,
        function: FunctionId,
        node: NodeId,
        returns: SlotId,
        annotation: Option<&TypeExpr>,
    ) {
        if let Some(TypeExpr::Guard { ty, .. }) = annotation {
            let guard_type = self.resolve_type(ty);

            self.model.set_guard_type(function, guard_type);
        }

        let has_no_returns = self
            .ast()
            .kind(node)
            .as_scope()
            .is_none_or(|scope| scope.scope().return_statements.is_empty());

        if let Some(annotation) = annotation {
            let annotation_type = self.resolve_signature_type(annotation);

            self.widen(returns, annotation_type);
        } else if self.flow.state.is_reachable() {
            self.widen(returns, TypeId::NULL);
        } else if has_no_returns {
            self.widen(returns, TypeId::NEVER);
        }
    }

    pub(super) fn resolve_signature_type(&mut self, expr: &TypeExpr) -> TypeId {
        self.position.implicit_generics = true;

        let ty = self.resolve_type(expr);

        self.position.implicit_generics = false;

        ty
    }
}
