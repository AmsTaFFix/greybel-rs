use std::{iter, mem};

use greybel_core::ast::Assignment;
use greybel_core::syntax::greybel::Switch;
use greybel_core::{NodeId, NodeKind};
use greybel_symbols::Keyword;
use greybel_symbols::annotations::Tag;
use greybel_symbols::names::{ENTRY_KEY, ENTRY_VALUE, LOOP_INDEX_PREFIX, LOOP_INDEX_SUFFIX};

use super::Inference;
use super::flow::{FactTable, Guard};
use crate::diagnostic::DiagnosticKind;
use crate::model::{KeyRef, MapOrigin, ScopeId};
use crate::types::{Type, TypeId};

const MAX_LOOP_ITERATIONS: usize = 8;

impl<'a> Inference<'a> {
    pub(crate) fn infer_block(&mut self, body: &[NodeId]) {
        let mut terminator = None;
        let mut has_dead_code_report = false;

        for &statement in body {
            if (self.is_interrupted)() {
                return;
            }

            if matches!(
                self.ast().kind(statement),
                NodeKind::Noop(_) | NodeKind::TypeStatement(_)
            ) {
                continue;
            }

            if let Some(terminator) = terminator
                && !has_dead_code_report
                && !self.ast().span(statement).is_empty()
            {
                self.report(
                    DiagnosticKind::DeadCodeAfterTerminator,
                    statement,
                    format!("Unreachable code after {terminator}."),
                );
                has_dead_code_report = true;
            }

            let is_entry_reachable = self.flow.state.is_reachable();

            self.infer_statement(statement);
            if is_entry_reachable && !self.flow.state.is_reachable() {
                terminator = Some(self.terminator_name(statement));
            }
        }
    }

    fn terminator_name(&self, statement: NodeId) -> &'a str {
        let ast = self.ast();
        let callee_name = |expression: NodeId| {
            let callee = match ast.kind(expression) {
                NodeKind::Call(call) => call.base,
                _ => expression,
            };

            ast.text(callee).unwrap_or(Keyword::Function.as_str())
        };

        match ast.kind(statement) {
            NodeKind::Return(_) => Keyword::Return.as_str(),
            NodeKind::Break(_) => Keyword::Break.as_str(),
            NodeKind::Continue(_) => Keyword::Continue.as_str(),
            NodeKind::If(_) => Keyword::If.as_str(),
            NodeKind::While(_) => Keyword::While.as_str(),
            NodeKind::For(_) => Keyword::For.as_str(),
            NodeKind::CallStatement(statement) => callee_name(statement.expression),
            NodeKind::Assignment(assignment) => callee_name(assignment.init),
            _ => callee_name(statement),
        }
    }

    fn infer_greybel_statement(&mut self, node: NodeId) {
        let ast = self.ast();

        match ast.kind(node) {
            NodeKind::Enum(enumeration) => {
                self.infer_statement(enumeration.assignment);
                self.register_enum_type(node, enumeration);
            }
            NodeKind::DestructuringAssignment(assignment) => {
                for &statement in ast.list(assignment.statements) {
                    self.infer_statement(statement);
                }
            }
            NodeKind::Switch(switch) => {
                for &statement in ast.list(switch.statements) {
                    match ast.kind(statement) {
                        NodeKind::If(chain) => self.infer_if(ast.list(chain.clauses), Some(switch)),
                        _ => self.infer_statement(statement),
                    }
                }

                self.validate_switch_cases(node, switch);
            }
            NodeKind::Export(export) => {
                self.validate_export(node);
                self.insert_exports_map();

                for &statement in ast.list(export.statements) {
                    self.infer_statement(statement);
                }
            }
            NodeKind::Class(class) => {
                if class.has_export {
                    self.validate_export(node);
                    self.insert_exports_map();
                }

                for &statement in ast.list(class.statements) {
                    self.infer_statement(statement);
                }

                self.register_class(node, class);
            }
            NodeKind::Assert(assert) => {
                self.infer_value(assert.condition);

                let guard = self.condition_guard(assert.condition);

                if let Some(message) = assert.message {
                    self.infer_value(message);
                }

                self.flow.refine(&mut self.types, &guard.true_facts);
            }
            _ => {}
        }
    }

    fn infer_assignment(&mut self, node: NodeId, assignment: &Assignment) {
        self.validate_self_assignment(assignment.variable, assignment.init);
        self.position.custom_map = self.custom_map_at(node, assignment.init);
        self.add_literal_contracts(assignment.variable, assignment.init);

        let mut value = self.infer_value(assignment.init);

        self.position.custom_map = None;

        let annotation_type = self.annotated_type_at(node);

        if let Some(annotation_type) = annotation_type {
            self.validate_declared_type(assignment.variable, annotation_type, value);
            self.add_node_conformance(assignment.init, value, annotation_type);
            value = annotation_type;
        }

        self.assign(assignment.variable, value, assignment.init);
        self.add_assignment_conformances(assignment.variable, assignment.init, value);

        if annotation_type.is_some()
            && let &[slot] = self
                .references
                .slots(self.position.site(assignment.variable))
        {
            self.declarations.variable_types.insert(slot, value);
        }
    }

    pub(crate) fn infer_statement(&mut self, node: NodeId) {
        let ast = self.ast();

        match ast.kind(node) {
            NodeKind::Assignment(assignment) => {
                self.infer_assignment(node, assignment);
            }
            NodeKind::CallStatement(statement) => {
                self.infer_value(statement.expression);
            }
            NodeKind::Return(statement) => {
                let value = match statement.argument {
                    Some(argument) => self.infer_value(argument),
                    None => TypeId::NULL,
                };

                if let ScopeId::Function(function) = self.position.scope {
                    let data = self.model.function(function);
                    let has_annotation = data.doc.as_ref().is_some_and(|doc| doc.returns.is_some());
                    let (slot, site) = (data.return_slot, data.site);

                    if has_annotation {
                        let name = self.function_name(site.node);
                        let annotation_type = self.model.slot_type(slot);

                        self.validate_against_annotation(
                            node,
                            Tag::Returns,
                            &name,
                            annotation_type,
                            value,
                        );
                        self.add_conformance(value, annotation_type);
                    } else {
                        self.widen(slot, value);
                    }
                }

                self.flow.state.set_unreachable();
            }
            NodeKind::If(statement) => self.infer_if(ast.list(statement.clauses), None),
            NodeKind::While(statement) => {
                let condition = statement.condition;

                self.infer_loop(node, ast.list(statement.body), |this| {
                    this.infer_value(condition);

                    (
                        this.condition_guard(condition),
                        this.is_always_true(condition),
                    )
                });
            }
            NodeKind::For(statement) => {
                let iterable = self.infer_value(statement.sequence);
                let item = self.iteration_item_type(node, iterable);

                let index = self.identifier_name(statement.variable).map(|name| {
                    let index = self.model.insert_variable(
                        self.position.scope,
                        &format!("{LOOP_INDEX_PREFIX}{name}{LOOP_INDEX_SUFFIX}"),
                    );

                    self.widen(index, TypeId::NUMBER);

                    index
                });

                self.infer_loop(node, ast.list(statement.body), |this| {
                    this.assign(statement.variable, item, statement.sequence);
                    if let Some(index) = index {
                        this.flow.add_assignment(this.position.scope, index);
                        this.flow.state.assign(index, TypeId::NUMBER);
                    }

                    (Guard::default(), false)
                });
            }
            NodeKind::Enum(_)
            | NodeKind::DestructuringAssignment(_)
            | NodeKind::Switch(_)
            | NodeKind::Export(_)
            | NodeKind::Class(_)
            | NodeKind::Assert(_) => {
                self.infer_greybel_statement(node);
            }
            NodeKind::Break(_) => self.flow.exit_iteration(true),
            NodeKind::Continue(_) => self.flow.exit_iteration(false),
            NodeKind::Noop(_) | NodeKind::InvalidCodeExpression(_) | NodeKind::TypeStatement(_) => {
            }
            NodeKind::Import(_)
            | NodeKind::Include(_)
            | NodeKind::ImportCode(_)
            | NodeKind::Envar(_)
            | NodeKind::Inject(_)
            | NodeKind::File(_)
            | NodeKind::Line(_)
            | NodeKind::Debugger(_) => {
                self.infer_directive(node);
            }
            _ => {
                self.infer_value(node);
            }
        }
    }

    fn infer_if(&mut self, clauses: &[NodeId], switch: Option<&Switch>) {
        let ast = self.ast();
        let entry = self.flow.state.clone();
        let mut previous_false = FactTable::default();
        let mut ends = Vec::new();
        let mut has_else = false;

        for (index, &clause) in clauses.iter().enumerate() {
            self.flow.state = self
                .flow
                .clone_with_facts(&mut self.types, &entry, &previous_false);

            match ast.kind(clause) {
                NodeKind::IfClause(clause) => {
                    self.infer_value(clause.condition);
                    self.validate_condition(clause.condition);

                    let guard = match switch {
                        Some(switch) => {
                            self.switch_case_guard(switch.subject, &switch.cases[index])
                        }
                        None => self.condition_guard(clause.condition),
                    };

                    self.flow.refine(&mut self.types, &guard.true_facts);
                    self.infer_block(ast.list(clause.body));
                    previous_false =
                        previous_false.intersection(&guard.false_facts, &mut self.types);
                }
                NodeKind::ElseClause(clause) => {
                    self.infer_block(ast.list(clause.body));
                    has_else = true;
                }
                _ => continue,
            }

            ends.push(mem::take(&mut self.flow.state));
        }

        if !has_else {
            ends.push(
                self.flow
                    .clone_with_facts(&mut self.types, &entry, &previous_false),
            );
        }

        self.flow.state = self.join_all_flows(ends);
    }

    fn infer_loop(
        &mut self,
        node: NodeId,
        body: &[NodeId],
        mut start_iteration: impl FnMut(&mut Self) -> (Guard, bool),
    ) {
        let key = (self.position.site(node), self.position.context.current);
        let entry = mem::take(&mut self.flow.state);
        let mut header = match self.flow.loop_back_state(&key).cloned() {
            Some(back) => self.join_flows(entry.clone(), &back),
            None => entry.clone(),
        };
        let report_counts = self.pass.report_counts();
        let document_count = self.pass.visits.documents.len();
        let rollback_point = self.node_types.rollback_point();
        let mut iteration = 1;
        let max_iterations = if self.pass.index == 0 {
            1
        } else {
            MAX_LOOP_ITERATIONS
        };

        if max_iterations > 1 {
            self.node_types.enter_repeatable_loop();
        }

        loop {
            self.flow.state = header.clone();

            let (guard, is_endless) = start_iteration(self);

            self.flow.enter_loop();
            self.flow.refine(&mut self.types, &guard.true_facts);
            self.infer_block(body);

            let frame = self.flow.exit_loop();
            let end = mem::take(&mut self.flow.state);
            let back = self.join_all_flows(iter::once(end).chain(frame.continue_states));
            let next_header = self.join_flows(entry.clone(), &back);
            let is_stable = next_header == header;

            if is_stable
                || iteration == max_iterations
                || self.pass.visits.documents.len() != document_count
            {
                if !is_stable {
                    self.pass.visits.unstable_units.insert(self.position.unit);
                    self.pass.has_changes = true;
                }

                self.flow.insert_loop_back_state(key, back);

                let mut exits = frame.break_states;

                if !is_endless {
                    exits.push(self.flow.clone_with_facts(
                        &mut self.types,
                        &header,
                        &guard.false_facts,
                    ));
                }

                self.flow.state = self.join_all_flows(exits);
                if max_iterations > 1 {
                    self.node_types.exit_repeatable_loop();
                }

                return;
            }

            self.pass.truncate_reports(report_counts);
            self.node_types.roll_back(rollback_point);

            header = next_header;
            iteration += 1;
        }
    }

    fn iteration_item_type(&mut self, node: NodeId, iterable: TypeId) -> TypeId {
        let iterable = self.types.erase_type_parameters(iterable);
        let variants: Vec<TypeId> = self.types.variants(iterable).collect();
        let items: Vec<TypeId> = variants
            .into_iter()
            .map(
                |variant| match self.types.get(self.types.without_literal(variant)).clone() {
                    Type::List(item) => item,
                    Type::String => TypeId::STRING,
                    Type::Any => TypeId::ANY,
                    Type::Map { key, value } => self.key_value_pair_type(node, key, value),
                    Type::Object(map) => {
                        let (key, value) = self.entry_types(map);

                        self.key_value_pair_type(node, key, value)
                    }
                    Type::Class(_) => self.key_value_pair_type(node, TypeId::ANY, TypeId::ANY),
                    _ => TypeId::UNKNOWN,
                },
            )
            .collect();

        self.types.union_all(items)
    }

    fn key_value_pair_type(&mut self, node: NodeId, key: TypeId, value: TypeId) -> TypeId {
        let map = self.model.insert_map_in(
            MapOrigin::Iteration(self.position.site(node)),
            self.position.context.current,
        );
        let object = self.object_type(map);

        self.assign_entry(object, KeyRef::String(ENTRY_KEY), key);
        self.assign_entry(object, KeyRef::String(ENTRY_VALUE), value);

        object
    }
}
