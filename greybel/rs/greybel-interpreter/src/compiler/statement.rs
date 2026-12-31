use greybel_core::ast::NodeList;
use greybel_core::syntax::Function;
use greybel_core::syntax::greybel::Assert;
use greybel_core::{BinaryOp, Dialect, Keyword, NodeId, NodeKind};
use greybel_documents::{NativeImportMode, OnceSite};
use greybel_symbols::names::EXIT;

use super::expression::Access;
use super::name::FunctionAssignment;
use super::{Compiler, Label, Usage};
use crate::bytecode::{EntryCache, Local, LookupCache, Op, Operand, Operator, Truthy};
use crate::error::CompileError;
use crate::value::Value;

type Result<T = ()> = super::CompileResult<T>;

impl Compiler<'_> {
    pub fn compile_statement(&mut self, id: NodeId) -> Result {
        if self.debug() {
            self.emit_breakpoint(id);
        }

        if let Some(links) = self.find_chain_links(id) {
            let after = self.create_label();

            self.compile_optional_chain(links, |this| {
                this.compile_statement_kind(id)?;
                this.jump(Op::Jump(0), after, id);

                Ok(())
            })?;
            self.emit(Op::Pop, id);
            self.set_label(after);

            return Ok(());
        }

        self.compile_statement_kind(id)
    }

    fn compile_statement_kind(&mut self, id: NodeId) -> Result {
        let ast = self.ast();

        match self.kind(id) {
            NodeKind::Chunk(node) => self.compile_body(ast.list(node.body)),
            NodeKind::Member(node) => self.compile_member(
                node.base,
                node.identifier,
                Access {
                    optional: node.optional,
                    ..Access::STATEMENT
                },
            ),
            NodeKind::Index(node) => self.compile_index(
                node.base,
                node.index,
                true,
                Access {
                    optional: node.optional,
                    ..Access::STATEMENT
                },
            ),
            NodeKind::Identifier(_) => {
                self.compile_identifier(id, Access::STATEMENT);

                Ok(())
            }
            NodeKind::Assignment(node) if node.shorthand && self.evaluates_targets_once() => {
                self.compile_shorthand_assignment(id, node.variable, node.init)
            }
            NodeKind::Assignment(node) => self.compile_assignment(id, node.variable, node.init),
            NodeKind::Isa(_)
            | NodeKind::Binary(_)
            | NodeKind::Logical(_)
            | NodeKind::ComparisonGroup(_)
            | NodeKind::Bitwise(_)
            | NodeKind::Template(_)
            | NodeKind::Ternary(_)
            | NodeKind::Coalesce(_)
            | NodeKind::TypeAssertion(_) => self.compile_expression_statement(id),
            NodeKind::Return(node) => self.compile_return_statement(id, node.argument),
            NodeKind::Break(_) => {
                self.compile_break_statement(id);

                Ok(())
            }
            NodeKind::Continue(_) => {
                self.compile_continue_statement(id);

                Ok(())
            }
            NodeKind::Map(node) => self.compile_map(id, ast.list(node.fields), true),
            NodeKind::List(node) => self.compile_list(id, ast.list(node.items), true),
            NodeKind::Parenthesis(node) => self.compile_statement(node.expression),
            NodeKind::Enum(node) => self.compile_statement(node.assignment),
            NodeKind::Assert(node) => self.compile_assert_statement(id, node),
            NodeKind::DestructuringAssignment(node) => self.compile_body(ast.list(node.statements)),
            NodeKind::Class(node) => self.compile_export_body(id, node.has_export, node.statements),
            NodeKind::Switch(node) => self.compile_body(ast.list(node.statements)),
            NodeKind::Export(node) => self.compile_export_body(id, true, node.statements),
            NodeKind::Unary(node) => {
                self.compile_unary(id, node.operator, node.argument, Usage::Statement)
            }
            NodeKind::CallStatement(node) => match self.kind(node.expression) {
                NodeKind::Call(call) => {
                    self.compile_call(call.base, ast.list(call.arguments), true, call.optional)
                }
                _ => self.compile_statement(node.expression),
            },
            NodeKind::Call(node) => {
                self.compile_call(node.base, ast.list(node.arguments), true, node.optional)
            }
            NodeKind::While(node) => self.compile_while_loop(node.condition, ast.list(node.body)),
            NodeKind::If(node) => self.compile_if_statement(id, ast.list(node.clauses)),
            NodeKind::For(node) => {
                self.compile_for_loop(id, node.variable, node.sequence, ast.list(node.body))
            }
            NodeKind::Import(node) => {
                self.compile_import_statement(id, node.name)?;

                self.compile_body(ast.list(node.bindings))
            }
            NodeKind::Include(node) => self.compile_include_statement(id, node.type_only),
            NodeKind::Debugger(_) => {
                self.emit_debugger(id);

                Ok(())
            }
            NodeKind::ImportCode(node) => self.import_code(id, node.evaluation, true),
            NodeKind::Literal(_)
            | NodeKind::Slice(_)
            | NodeKind::Function(_)
            | NodeKind::EmptyExpression(_)
            | NodeKind::Noop(_)
            | NodeKind::TypeStatement(_)
            | NodeKind::UnknownExpression(_)
            | NodeKind::InvalidCodeExpression(_)
            | NodeKind::Inject(_)
            | NodeKind::Envar(_)
            | NodeKind::Line(_)
            | NodeKind::File(_) => Ok(()),
            _ => Err(Box::new(self.create_unexpected_node_error(id))),
        }
    }

    fn emit_breakpoint(&mut self, id: NodeId) {
        self.emit(Op::Breakpoint, id);
    }

    fn emit_debugger(&mut self, id: NodeId) {
        self.emit(Op::EnableBreakpoint, id);
        self.emit(Op::Breakpoint, id);
    }

    fn compile_expression_statement(&mut self, id: NodeId) -> Result {
        self.compile_expression(id)?;
        self.emit(Op::Pop, id);

        Ok(())
    }

    fn compile_assert_statement(&mut self, id: NodeId, node: &Assert) -> Result {
        if Assert::is_removed(&self.options.environment) {
            return Ok(());
        }

        let end = self.create_label();
        let jump = Op::JumpIf {
            target: 0,
            when: Truthy::True,
            push_condition: false,
        };

        self.compile_expression(node.condition)?;
        self.jump(jump, end, id);

        let exit = self.insert_key(EXIT);

        self.emit(
            Op::GetVariable {
                key: exit,
                invoke: false,
                discard: false,
                cache: LookupCache::default(),
            },
            id,
        );

        match node.message {
            Some(message) => self.compile_expression(message)?,
            None => {
                let line = self.location(id).line;

                self.push(
                    Value::from_string(Assert::default_message(&node.filename, line)),
                    id,
                );
            }
        }

        self.emit(
            Op::Call {
                arguments: 1,
                discard: true,
            },
            id,
        );
        self.set_label(end);

        Ok(())
    }

    fn compile_break_statement(&mut self, id: NodeId) {
        if let Some(&(_, exit)) = self.loops().last() {
            self.jump(Op::Jump(0), exit, id);
        }
    }

    fn compile_continue_statement(&mut self, id: NodeId) {
        if let Some(&(next, _)) = self.loops().last() {
            self.jump(Op::Jump(0), next, id);
        }
    }

    fn compile_export_body(
        &mut self,
        id: NodeId,
        has_export: bool,
        statements: NodeList,
    ) -> Result {
        if has_export && self.module_depth == 0 {
            return Err(Box::new(CompileError::ExportOutsideModule {
                location: self.location(id),
            }));
        }

        self.compile_body(self.ast().list(statements))
    }

    fn compile_import_statement(&mut self, id: NodeId, name: NodeId) -> Result {
        let Some(target) = self.dependency(id) else {
            return Ok(());
        };
        let (slot, code) = self.import(target)?;
        let name = self.insert_key(self.name(name).unwrap_or_default());

        self.emit(Op::Import { slot, code }, id);
        self.emit(Op::Export(slot), id);
        self.emit(
            Op::AssignLocal {
                key: name,
                cache: EntryCache::default(),
            },
            id,
        );

        Ok(())
    }

    fn compile_include_statement(&mut self, id: NodeId, type_only: bool) -> Result {
        if type_only {
            return Ok(());
        }

        if let Some(OnceSite::Run(run)) = self.graph.once_plan().site(self.module(), id) {
            return self.run_once_files(run);
        }

        match self.dependency(id) {
            Some(target) => self.include(target),
            None => Ok(()),
        }
    }

    pub(crate) fn import_code(&mut self, id: NodeId, eval: bool, discard: bool) -> Result {
        if !eval {
            return Ok(());
        }

        if self.options.native_imports == NativeImportMode::Call {
            let key = self.insert_key(Keyword::ImportCode.as_str());

            self.emit(
                Op::GetVariable {
                    key,
                    invoke: true,
                    discard,
                    cache: LookupCache::default(),
                },
                id,
            );

            return Ok(());
        }

        match self.graph.once_plan().site(self.module(), id) {
            Some(OnceSite::Run(run)) => self.run_once_files(run),
            _ => Ok(()),
        }
    }

    pub(crate) fn compile_expression_defaults(&mut self, parameters: &[NodeId]) -> Result {
        for &parameter in parameters {
            let (variable, init) = match self.kind(parameter) {
                NodeKind::Assignment(node) => (node.variable, node.init),
                _ => continue,
            };

            if Function::is_literal_default(self.ast().nodes(), init) {
                continue;
            }

            let skip = self.create_label();
            let reference = Access {
                reference: true,
                discard: false,
                optional: false,
            };

            self.compile_identifier(variable, reference);
            self.push(Value::Null, variable);
            self.emit(Op::new_binary(Operator::from(BinaryOp::Equal)), parameter);
            self.jump(Self::create_jump_if_false(), skip, parameter);
            self.compile_assignment(parameter, variable, init)?;
            self.set_label(skip);
        }

        Ok(())
    }

    fn compile_assignment(&mut self, id: NodeId, variable: NodeId, init: NodeId) -> Result {
        let op = self.compile_assignment_target(variable)?;
        let function_name =
            FunctionAssignment::find(self.ast(), variable, init).map(|assignment| assignment.name);

        self.compile_expression_with_capture(init, true)?;
        self.assign_function_name(function_name);
        self.emit(op, id);

        Ok(())
    }

    fn assign_function_name(&mut self, name: Option<String>) {
        let Some(name) = name else { return };
        let Some(Op::Function { code, .. }) = self.code_builder().code.ops.last() else {
            return;
        };
        let code = *code;

        self.codes[code.0 as usize]
            .as_mut()
            .expect("a compiled function has a code block")
            .name = Some(name.into());
    }

    fn evaluates_targets_once(&self) -> bool {
        self.options.dialect == Dialect::MiniScript
    }

    fn compile_shorthand_assignment(
        &mut self,
        id: NodeId,
        variable: NodeId,
        init: NodeId,
    ) -> Result {
        let target = self.unwrap(variable);
        let NodeKind::Binary(binary) = self.kind(init) else {
            return self.compile_assignment(id, variable, init);
        };
        let (operator, read, value) = (binary.operator, binary.left, binary.right);

        match self.kind(target) {
            NodeKind::Index(node) if !self.is_super(node.base) => {
                let call = match self.kind(read) {
                    NodeKind::Index(read) => read.is_statement_start.then_some(0),
                    _ => None,
                };

                self.compile_expression(node.base)?;
                self.compile_expression(node.index)?;
                self.emit(Op::Duplicate(2), target);
                self.emit(
                    Op::GetProperty {
                        call,
                        discard: false,
                    },
                    node.index,
                );
                self.compile_expression_with_capture(value, true)?;
                self.emit(Op::new_binary(Operator::from(operator)), init);
                self.emit(Op::Assign, id);
            }
            NodeKind::Member(node) if !self.is_super(node.base) => {
                let key = self.insert_key(self.name(node.identifier).unwrap_or_default());

                self.compile_expression(node.base)?;
                self.emit(Op::Duplicate(1), target);
                self.emit(
                    Op::GetMember {
                        key: key.clone(),
                        call: Some(0),
                        discard: false,
                    },
                    node.identifier,
                );
                self.compile_expression_with_capture(value, true)?;
                self.emit(Op::new_binary(Operator::from(operator)), init);
                self.emit(Op::AssignMember(key), id);
            }
            _ => return self.compile_assignment(id, variable, init),
        }

        Ok(())
    }

    fn compile_assignment_target(&mut self, variable: NodeId) -> Result<Op> {
        let mut target = self.unwrap(variable);

        if let NodeKind::Unary(node) = self.kind(target) {
            target = self.unwrap(node.argument);
        }

        let op = match self.kind(target) {
            NodeKind::Member(node) => {
                self.compile_expression(node.base)?;

                Op::AssignMember(self.insert_key(self.name(node.identifier).unwrap_or_default()))
            }
            NodeKind::Index(node) => {
                self.compile_expression(node.base)?;
                self.compile_expression(node.index)?;

                Op::Assign
            }
            NodeKind::Identifier(_) => self.assign_local(self.name(target).unwrap_or_default()),
            _ => {
                self.compile_expression(target)?;
                self.push(Value::Null, target);

                Op::Assign
            }
        };

        Ok(op)
    }

    fn assign_local(&mut self, name: &str) -> Op {
        match self.slot(name) {
            Some(slot) => Op::AssignSlot {
                slot,
                value: Operand::Stack,
            },
            None => Op::AssignLocal {
                key: self.insert_key(name),
                cache: EntryCache::default(),
            },
        }
    }

    fn compile_return_statement(&mut self, id: NodeId, argument: Option<NodeId>) -> Result {
        if self.is_top_level() {
            return argument.map_or(Ok(()), |argument| self.compile_statement(argument));
        }

        match argument {
            Some(argument) => self.compile_expression(argument)?,
            None => self.push(Value::Null, id),
        }

        self.emit(Op::Return(None), id);

        Ok(())
    }

    fn compile_while_loop(&mut self, condition: NodeId, body: &[NodeId]) -> Result {
        let start = self.create_label();
        let check = self.create_label();
        let end = self.create_label();

        self.jump(Op::Jump(0), check, condition);
        self.set_label(start);
        self.loops().push((check, end));
        self.compile_body(body)?;
        self.loops().pop();
        self.set_label(check);
        self.compile_expression(condition)?;

        let repeat = Op::JumpIf {
            target: 0,
            when: Truthy::SemiTrue,
            push_condition: false,
        };

        self.jump(repeat, start, condition);
        self.set_label(end);

        Ok(())
    }

    fn compile_if_statement(&mut self, id: NodeId, clauses: &[NodeId]) -> Result {
        let end = self.create_label();

        for (index, &clause) in clauses.iter().enumerate() {
            self.compile_if_clause(id, clause, end, index == 0)?;
        }

        self.set_label(end);

        Ok(())
    }

    fn compile_if_clause(
        &mut self,
        id: NodeId,
        clause: NodeId,
        end: Label,
        has_statement_breakpoint: bool,
    ) -> Result {
        if self.debug() && !has_statement_breakpoint {
            self.emit_breakpoint(clause);
        }

        match self.kind(clause) {
            NodeKind::IfClause(node) => {
                let next = self.create_label();

                self.compile_expression(node.condition)?;
                self.jump(Self::create_jump_if_false(), next, id);
                self.compile_body(self.ast().list(node.body))?;
                self.jump(Op::Jump(0), end, id);
                self.set_label(next);

                Ok(())
            }
            NodeKind::ElseClause(node) => self.compile_body(self.ast().list(node.body)),
            _ => Err(Box::new(self.create_unexpected_node_error(clause))),
        }
    }

    fn compile_for_loop(
        &mut self,
        id: NodeId,
        variable: NodeId,
        sequence: NodeId,
        body: &[NodeId],
    ) -> Result {
        let name = self.name(variable).unwrap_or_default();
        let index = Self::format_loop_index(name);
        let next = self.create_label();
        let end = self.create_label();

        self.push(-1.0, id);

        let assign_index = self.assign_local(&index);

        self.emit(assign_index, id);
        self.compile_expression(sequence)?;
        self.emit(Op::PushIterator, sequence);

        let start = self.create_label();

        self.jump(Op::Jump(0), next, sequence);
        self.set_label(start);
        self.loops().push((next, end));
        self.compile_body(body)?;
        self.loops().pop();
        self.set_label(next);

        let step = match (self.slot(name), self.slot(&index)) {
            (Some(variable), Some(index)) => Op::NextSlot {
                variable,
                index,
                body: 0,
            },
            _ => Op::Next {
                variable: Local::new_box(&self.insert_key(name)),
                index: Local::new_box(&self.insert_key(&index)),
                body: 0,
            },
        };

        self.jump(step, start, sequence);
        self.set_label(end);
        self.emit(Op::PopIterator, sequence);

        Ok(())
    }
}
