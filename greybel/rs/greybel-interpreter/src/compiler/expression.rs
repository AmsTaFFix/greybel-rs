use greybel_core::syntax::greybel::Template;
use greybel_core::{BinaryOp, Dialect, LiteralValue, LogicalOp, NodeId, NodeKind, UnaryOp};
use greybel_symbols::names::{GLOBALS, LOCALS, OUTER, SELF, SUPER};

use super::{Compiler, OptionalChain, Usage};
use crate::bytecode::{LookupCache, Op, Operator, Scope, Truthy, UnaryOperator};
use crate::value::{Param, Value};

type Result<T = ()> = super::CompileResult<T>;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Access {
    pub reference: bool,
    pub discard: bool,
    pub optional: bool,
}

impl Access {
    pub const STATEMENT: Self = Self {
        reference: false,
        discard: true,
        optional: false,
    };

    fn from_optional(optional: bool) -> Self {
        Self {
            optional,
            ..Self::default()
        }
    }
}

impl Compiler<'_> {
    pub fn compile_expression(&mut self, id: NodeId) -> Result {
        self.compile_expression_with_capture(id, false)
    }

    pub(crate) fn compile_expression_with_capture(
        &mut self,
        id: NodeId,
        capture_outer: bool,
    ) -> Result {
        if let Some(links) = self.find_chain_links(id) {
            return self.compile_optional_chain(links, |this| {
                this.compile_expression_with_capture(id, capture_outer)
            });
        }

        match self.kind(id) {
            NodeKind::Member(node) => self.compile_member(
                node.base,
                node.identifier,
                Access::from_optional(node.optional),
            ),
            NodeKind::Index(node) => self.compile_index(
                node.base,
                node.index,
                node.is_statement_start,
                Access::from_optional(node.optional),
            ),
            NodeKind::Slice(node) => {
                self.compile_slice(id, node.base, node.left, node.right, node.optional)
            }
            NodeKind::Ternary(node) => {
                self.compile_ternary(id, node.condition, node.then_branch, node.else_branch)
            }
            NodeKind::Coalesce(node) => self.compile_coalesce(id, node.left, node.right),
            NodeKind::TypeAssertion(node) => self.compile_expression(node.expression),
            NodeKind::Identifier(_) => {
                self.compile_identifier(id, Access::default());

                Ok(())
            }
            NodeKind::Isa(node) => self.compile_operation(node.left, node.right, Operator::Isa, id),
            NodeKind::Binary(_) | NodeKind::Logical(_) => self.compile_operation_chain(id),
            NodeKind::ComparisonGroup(node) => self.compile_comparison_group(
                id,
                self.ast().list(node.expressions),
                &node.operators,
            ),
            NodeKind::Map(node) => self.compile_map(id, self.ast().list(node.fields), false),
            NodeKind::List(node) => self.compile_list(id, self.ast().list(node.items), false),
            NodeKind::Function(node) => self.compile_function(
                id,
                self.ast().list(node.parameters),
                self.ast().list(node.body),
                capture_outer,
            ),
            NodeKind::Parenthesis(node) => match self.find_parenthesized_reference(node.expression)
            {
                Some(target) => self.compile_expression(target),
                None => self.compile_expression_with_capture(node.expression, capture_outer),
            },
            NodeKind::Unary(node) => {
                self.compile_unary(id, node.operator, node.argument, Usage::Value)
            }
            NodeKind::Call(node) => self.compile_call(
                node.base,
                self.ast().list(node.arguments),
                false,
                node.optional,
            ),
            NodeKind::Bitwise(node) => {
                self.compile_operation(node.left, node.right, Operator::Bitwise(node.operator), id)
            }
            NodeKind::ImportCode(node) => self.import_code(id, node.evaluation, false),
            NodeKind::Template(node) => self.compile_template(id, node),
            NodeKind::Literal(_)
            | NodeKind::EmptyExpression(_)
            | NodeKind::Inject(_)
            | NodeKind::Envar(_)
            | NodeKind::Line(_)
            | NodeKind::File(_) => {
                self.push_constant(id);

                Ok(())
            }
            _ => Err(Box::new(self.create_unexpected_node_error(id))),
        }
    }

    fn push_constant(&mut self, id: NodeId) {
        let value = match self.kind(id) {
            NodeKind::Literal(node) => {
                Value::from_literal(self.ast(), &node.value, node.has_negation)
            }
            NodeKind::Inject(_) => self
                .graph()
                .module(self.module())
                .injection(id)
                .unwrap_or_default()
                .into(),
            NodeKind::Envar(node) => self.environment(&self.ast().read(node.name)),
            NodeKind::Line(_) => Value::from(f64::from(self.location(id).line)),
            NodeKind::File(node) => Value::from_string(Self::extract_file_name(&node.filename)),
            _ => Value::Null,
        };

        self.push(value, id);
    }

    fn compile_template(&mut self, id: NodeId, node: &Template) -> Result {
        let source = self.ast().source();
        let pieces: Vec<String> = node
            .texts
            .iter()
            .map(|&span| Template::text(source, span).into_owned())
            .collect();
        let expressions = self.ast().list(node.expressions).to_vec();
        let add = Op::new_binary(BinaryOp::Add.into());

        self.push(Value::from_string(pieces[0].clone()), id);

        for (index, &expression) in expressions.iter().enumerate() {
            self.compile_expression(expression)?;
            self.emit(add.clone(), id);

            let piece = &pieces[index + 1];

            if !piece.is_empty() {
                self.push(Value::from_string(piece.clone()), id);
                self.emit(add.clone(), id);
            }
        }

        Ok(())
    }

    fn compile_slice(
        &mut self,
        id: NodeId,
        base: NodeId,
        left: NodeId,
        right: NodeId,
        optional: bool,
    ) -> Result {
        self.compile_expression(base)?;
        if optional {
            self.emit_optional_check(base);
        }

        self.compile_expression(left)?;
        self.compile_expression(right)?;
        self.emit(Op::Slice, id);

        Ok(())
    }

    fn compile_operation_chain(&mut self, id: NodeId) -> Result {
        let chain = self.ast().operator_chain(id);
        let (constant_links, value) = self.evaluate_constant_prefix(chain.first, &chain.links);

        match (constant_links.checked_sub(1), value) {
            (Some(last), Some(value)) => self.push(value, chain.links[last]),
            _ => self.compile_expression(chain.first)?,
        }

        for &link in &chain.links[constant_links..] {
            match self.kind(link) {
                NodeKind::Binary(node) => {
                    self.compile_expression(node.right)?;
                    self.emit(Op::new_binary(node.operator.into()), link);
                }
                NodeKind::Logical(node) => self.compile_logical(link, node.right, node.operator)?,
                _ => {}
            }
        }

        Ok(())
    }

    fn compile_logical(&mut self, id: NodeId, right: NodeId, operator: LogicalOp) -> Result {
        let skip = self.create_label();
        let (when, operator) = match operator {
            LogicalOp::And => (Truthy::False, Operator::And),
            LogicalOp::Or => (Truthy::True, Operator::Or),
        };
        let jump = Op::JumpIf {
            target: 0,
            when,
            push_condition: true,
        };

        self.jump(jump, skip, id);
        self.compile_expression(right)?;
        self.emit(Op::new_binary(operator), id);
        self.set_label(skip);

        Ok(())
    }

    fn evaluate_constant_prefix(&self, first: NodeId, links: &[NodeId]) -> (usize, Option<Value>) {
        let Some(mut value) = self.evaluate_constant(first) else {
            return (0, None);
        };
        let mut constant_links = 0;

        for &link in links {
            let NodeKind::Binary(node) = self.kind(link) else {
                break;
            };
            let Some(next) = self
                .evaluate_constant(node.right)
                .and_then(|right| Value::apply_scalar_binary(node.operator, &value, &right))
            else {
                break;
            };

            value = next;
            constant_links += 1;
        }

        (constant_links, Some(value))
    }

    fn compile_comparison_group(
        &mut self,
        id: NodeId,
        expressions: &[NodeId],
        operators: &[BinaryOp],
    ) -> Result {
        for &expression in expressions {
            self.compile_expression(expression)?;
        }

        self.emit(Op::Comparison(operators.into()), id);

        Ok(())
    }

    fn evaluate_constant(&self, id: NodeId) -> Option<Value> {
        match self.kind(self.unwrap(id)) {
            NodeKind::Literal(node) => {
                match Value::from_literal(self.ast(), &node.value, node.has_negation) {
                    value @ (Value::Number(_) | Value::String(_)) => Some(value),
                    _ => None,
                }
            }
            NodeKind::Binary(_) => {
                let chain = self.ast().operator_chain(self.unwrap(id));
                let (constant_links, value) =
                    self.evaluate_constant_prefix(chain.first, &chain.links);

                value.filter(|_| constant_links == chain.links.len())
            }
            _ => None,
        }
    }

    fn compile_operation(
        &mut self,
        left: NodeId,
        right: NodeId,
        operator: Operator,
        id: NodeId,
    ) -> Result {
        self.compile_expression(left)?;
        self.compile_expression(right)?;
        self.emit(Op::new_binary(operator), id);

        Ok(())
    }

    pub(crate) fn is_super(&self, id: NodeId) -> bool {
        self.name(self.unwrap(id)) == Some(SUPER)
    }

    fn find_parenthesized_reference(&self, id: NodeId) -> Option<NodeId> {
        if self.options.dialect == Dialect::MiniScript {
            return None;
        }

        let NodeKind::Unary(node) = self.kind(self.unwrap(id)) else {
            return None;
        };
        let target = self.unwrap(node.argument);

        (node.operator == UnaryOp::AddressOf
            && matches!(self.kind(target), NodeKind::Member(_) | NodeKind::Index(_)))
        .then_some(target)
    }

    pub(crate) fn is_self(&self, id: NodeId) -> bool {
        self.name(self.unwrap(id)) == Some(SELF)
    }

    fn is_null(&self, id: NodeId) -> bool {
        matches!(
            self.kind(self.unwrap(id)),
            NodeKind::Literal(node) if node.value == LiteralValue::Nil
        )
    }

    pub(crate) fn compile_member(
        &mut self,
        base: NodeId,
        identifier: NodeId,
        access: Access,
    ) -> Result {
        let name = self.name(identifier).unwrap_or_default();
        let call = (!access.reference).then_some(0);

        if self.is_super(base) {
            let key = Some(self.insert_key(name));

            self.emit(
                Op::GetSuperProperty {
                    key,
                    call,
                    discard: access.discard,
                },
                identifier,
            );
        } else if self.is_self(base) {
            let key = Some(self.insert_key(name));

            self.emit(
                Op::GetSelfProperty {
                    key,
                    call,
                    discard: access.discard,
                },
                identifier,
            );
        } else if self.is_null(base) && !access.optional {
            self.push(Value::Null, base);
            self.push(name, identifier);
            self.emit(
                Op::GetProperty {
                    call,
                    discard: access.discard,
                },
                identifier,
            );
        } else {
            self.compile_expression(self.unwrap(base))?;
            if access.optional {
                self.emit_optional_check(base);
            }

            let key = self.insert_key(name);

            self.emit(
                Op::GetMember {
                    key,
                    call,
                    discard: access.discard,
                },
                identifier,
            );
        }

        Ok(())
    }

    pub(crate) fn compile_index(
        &mut self,
        base: NodeId,
        index: NodeId,
        statement_start: bool,
        access: Access,
    ) -> Result {
        let invoke = if access.discard {
            !access.reference
        } else {
            statement_start && !access.reference
        };

        if self.is_super(base) {
            self.compile_expression(index)?;

            let call = (access.discard && invoke).then_some(0);

            self.emit(
                Op::GetSuperProperty {
                    key: None,
                    call,
                    discard: access.discard,
                },
                index,
            );
        } else if self.is_self(base) {
            self.compile_expression(index)?;
            self.emit(
                Op::GetSelfProperty {
                    key: None,
                    call: invoke.then_some(0),
                    discard: access.discard,
                },
                index,
            );
        } else {
            self.compile_expression(self.unwrap(base))?;
            if access.optional {
                self.emit_optional_check(base);
            }

            self.compile_expression(index)?;
            self.emit(
                Op::GetProperty {
                    call: invoke.then_some(0),
                    discard: access.discard,
                },
                index,
            );
        }

        Ok(())
    }

    pub(crate) fn compile_identifier(&mut self, id: NodeId, access: Access) {
        let name = self.name(id).unwrap_or_default();

        if let Some(slot) = self.slot(name) {
            let receiver = matches!(name, SELF | SUPER);

            if receiver && access.discard {
                return;
            }

            let name = self.insert_key(name);

            self.emit(
                Op::GetSlot {
                    slot,
                    key: name,
                    invoke: !receiver && !access.reference,
                    discard: access.discard,
                },
                id,
            );

            return;
        }

        let scope = match name {
            OUTER => Some(Scope::Outer),
            LOCALS => Some(Scope::Locals),
            GLOBALS => Some(Scope::Globals),
            _ => None,
        };
        let receiver = matches!(name, SELF | SUPER);

        if (scope.is_some() || receiver) && access.discard {
            return;
        }

        if let Some(scope) = scope {
            self.emit(Op::GetScope(scope), id);

            return;
        }

        let name = self.insert_key(name);

        self.emit(
            Op::GetVariable {
                key: name,
                invoke: !receiver && !access.reference,
                discard: access.discard,
                cache: LookupCache::default(),
            },
            id,
        );
    }

    pub(crate) fn compile_map(&mut self, id: NodeId, fields: &[NodeId], discard: bool) -> Result {
        if self.has_spread(fields) {
            return self.compile_spread_collection(id, fields, discard, true);
        }

        for &field in fields {
            let NodeKind::MapEntry(entry) = self.kind(field) else {
                return Err(Box::new(self.create_unexpected_node_error(field)));
            };

            self.compile_expression(entry.key)?;
            self.compile_expression(entry.value)?;
        }

        let entries = u32::try_from(fields.len()).expect("fewer than 2^32 entries");

        self.emit(Op::MakeMap { entries, discard }, id);

        Ok(())
    }

    pub(crate) fn compile_list(&mut self, id: NodeId, fields: &[NodeId], discard: bool) -> Result {
        if self.has_spread(fields) {
            return self.compile_spread_collection(id, fields, discard, false);
        }

        for &field in fields {
            let NodeKind::ListItem(item) = self.kind(field) else {
                return Err(Box::new(self.create_unexpected_node_error(field)));
            };

            self.compile_expression(item.value)?;
        }

        let items = u32::try_from(fields.len()).expect("fewer than 2^32 items");

        self.emit(Op::MakeList { items, discard }, id);

        Ok(())
    }

    fn has_spread(&self, fields: &[NodeId]) -> bool {
        fields
            .iter()
            .any(|&field| matches!(self.kind(field), NodeKind::Spread(_)))
    }

    fn compile_spread_collection(
        &mut self,
        id: NodeId,
        fields: &[NodeId],
        discard: bool,
        map: bool,
    ) -> Result {
        let add = Op::new_binary(BinaryOp::Add.into());
        let empty = |this: &mut Self, fields: &[NodeId]| {
            if map {
                this.compile_map(id, fields, false)
            } else {
                this.compile_list(id, fields, false)
            }
        };

        empty(self, &[])?;

        let spreads: Vec<Option<NodeId>> = fields
            .iter()
            .map(|&field| match self.kind(field) {
                NodeKind::Spread(spread) => Some(spread.argument),
                _ => None,
            })
            .collect();
        let mut index = 0;

        while index < fields.len() {
            if let Some(argument) = spreads[index] {
                self.compile_expression(argument)?;
                index += 1;
            } else {
                let end = spreads[index..]
                    .iter()
                    .position(Option::is_some)
                    .map_or(fields.len(), |offset| index + offset);

                empty(self, &fields[index..end])?;
                index = end;
            }

            self.emit(add.clone(), id);
        }

        if discard {
            self.emit(Op::Pop, id);
        }

        Ok(())
    }

    fn build_params(&mut self, parameters: &[NodeId]) -> Vec<Param> {
        parameters
            .iter()
            .map(|&parameter| match self.kind(parameter) {
                NodeKind::Assignment(node) => {
                    let name = self.name(node.variable).unwrap_or_default();
                    let default = match self.kind(node.init) {
                        NodeKind::Literal(literal) => {
                            Value::from_literal(self.ast(), &literal.value, literal.has_negation)
                        }
                        _ => Value::Null,
                    };

                    Param::with_default(self.insert_str(name), default)
                }
                _ => {
                    let name = self.name(parameter).unwrap_or_default();

                    Param::new(self.insert_str(name))
                }
            })
            .collect()
    }

    fn compile_function(
        &mut self,
        id: NodeId,
        parameters: &[NodeId],
        body: &[NodeId],
        capture_outer: bool,
    ) -> Result {
        let params = self.build_params(parameters);
        let layout = self.build_slot_layout(id, &params);
        let code = self.add_code_builder(false, |c| {
            if let Some(layout) = layout {
                c.use_slots(layout, &params);
            }

            c.compile_expression_defaults(parameters)?;
            c.compile_body(body)?;
            c.emit_internal(Op::Return(Some(Value::Null)));

            Ok(())
        })?;

        self.emit(
            Op::Function {
                params: params.into(),
                code,
                capture_outer,
            },
            id,
        );

        Ok(())
    }

    pub(crate) fn compile_unary(
        &mut self,
        id: NodeId,
        operator: UnaryOp,
        argument: NodeId,
        usage: Usage,
    ) -> Result {
        let discard = usage == Usage::Statement;
        let argument = self.unwrap(argument);
        let op = match operator {
            UnaryOp::AddressOf => {
                let access = Access {
                    reference: true,
                    discard,
                    optional: false,
                };

                return match self.kind(argument) {
                    NodeKind::Member(node) => self.compile_member(
                        node.base,
                        node.identifier,
                        Access {
                            optional: node.optional,
                            ..access
                        },
                    ),
                    NodeKind::Index(node) => {
                        let access = if discard { access } else { Access::default() };
                        let access = Access {
                            optional: node.optional,
                            ..access
                        };

                        self.compile_index(node.base, node.index, node.is_statement_start, access)
                    }
                    NodeKind::Identifier(_) => {
                        self.compile_identifier(argument, access);

                        Ok(())
                    }
                    _ if discard => self.compile_statement(argument),
                    _ => self.compile_expression(argument),
                };
            }
            UnaryOp::Not => UnaryOperator::Not,
            UnaryOp::Negate => UnaryOperator::Negate,
            UnaryOp::New => UnaryOperator::New,
        };
        let op = Op::Unary {
            operator: op,
            discard,
        };

        self.compile_expression(argument)?;
        self.emit(op, id);

        Ok(())
    }

    pub(crate) fn compile_call(
        &mut self,
        base: NodeId,
        arguments: &[NodeId],
        discard: bool,
        optional: bool,
    ) -> Result {
        let count = u32::try_from(arguments.len()).expect("fewer than 2^32 arguments");
        let (op, at) = if optional {
            self.compile_optional_callee(base, count, discard)?
        } else {
            self.compile_callee(base, count, discard)?
        };

        for &argument in arguments {
            self.compile_expression(argument)?;
        }

        self.emit(op, at);

        Ok(())
    }

    fn compile_callee(&mut self, base: NodeId, count: u32, discard: bool) -> Result<(Op, NodeId)> {
        let callee = self.unwrap(base);
        let call = Some(count);

        match self.kind(callee) {
            NodeKind::Member(node) if node.optional => {
                self.compile_expression(self.unwrap(node.base))?;
                self.emit_optional_check(node.base);

                let key = self.insert_key(self.name(node.identifier).unwrap_or_default());

                Ok((Op::GetMember { key, call, discard }, node.identifier))
            }
            NodeKind::Index(node) if node.optional => {
                self.compile_expression(self.unwrap(node.base))?;
                self.emit_optional_check(node.base);
                self.compile_expression(node.index)?;

                Ok((Op::GetProperty { call, discard }, node.index))
            }
            NodeKind::Member(node) if self.is_super(node.base) => {
                let key = Some(self.insert_key(self.name(node.identifier).unwrap_or_default()));
                let op = Op::GetSuperProperty { key, call, discard };

                Ok((op, base))
            }
            NodeKind::Member(node) if self.is_self(node.base) => {
                let key = Some(self.insert_key(self.name(node.identifier).unwrap_or_default()));
                let op = Op::GetSelfProperty { key, call, discard };

                Ok((op, node.identifier))
            }
            NodeKind::Member(node) if self.is_null(node.base) => {
                self.push(Value::Null, node.base);
                self.push(
                    self.name(node.identifier).unwrap_or_default(),
                    node.identifier,
                );

                Ok((Op::GetProperty { call, discard }, node.identifier))
            }
            NodeKind::Member(node) => {
                self.compile_expression(self.unwrap(node.base))?;

                let key = self.insert_key(self.name(node.identifier).unwrap_or_default());

                Ok((Op::GetMember { key, call, discard }, node.identifier))
            }
            NodeKind::Index(node) if self.is_super(node.base) => {
                self.compile_expression(node.index)?;

                let op = Op::GetSuperProperty {
                    key: None,
                    call,
                    discard,
                };

                Ok((op, node.index))
            }
            NodeKind::Index(node) if self.is_self(node.base) => {
                self.compile_expression(node.index)?;

                let op = Op::GetSelfProperty {
                    key: None,
                    call,
                    discard,
                };

                Ok((op, node.index))
            }
            NodeKind::Index(node) => {
                self.compile_expression(self.unwrap(node.base))?;
                self.compile_expression(node.index)?;

                Ok((Op::GetProperty { call, discard }, node.index))
            }
            NodeKind::Identifier(_) => {
                let access = Access {
                    reference: true,
                    discard: false,
                    optional: false,
                };

                self.compile_identifier(callee, access);

                let op = Op::Call {
                    arguments: count,
                    discard,
                };

                Ok((op, callee))
            }
            _ => {
                self.compile_expression(callee)?;

                let op = Op::Call {
                    arguments: count,
                    discard,
                };

                Ok((op, callee))
            }
        }
    }

    fn compile_optional_callee(
        &mut self,
        base: NodeId,
        count: u32,
        discard: bool,
    ) -> Result<(Op, NodeId)> {
        let callee = self.unwrap(base);
        let call = Some(count);

        match self.kind(callee) {
            NodeKind::Member(node) if self.is_self(node.base) || self.is_super(node.base) => {
                let key = Some(self.insert_key(self.name(node.identifier).unwrap_or_default()));
                let receiver_property = |key, call, discard| {
                    if self.is_super(node.base) {
                        Op::GetSuperProperty { key, call, discard }
                    } else {
                        Op::GetSelfProperty { key, call, discard }
                    }
                };
                let read = receiver_property(key.clone(), None, false);
                let op = receiver_property(key, call, discard);

                self.emit(read, node.identifier);
                self.emit_optional_method_check(callee, 1);

                Ok((op, node.identifier))
            }
            NodeKind::Member(node) => {
                self.compile_expression(self.unwrap(node.base))?;
                if node.optional {
                    self.emit_optional_check(node.base);
                }

                let key = self.insert_key(self.name(node.identifier).unwrap_or_default());

                self.emit(Op::Duplicate(1), node.identifier);
                self.emit(
                    Op::GetMember {
                        key: key.clone(),
                        call: None,
                        discard: false,
                    },
                    node.identifier,
                );
                self.emit_optional_method_check(callee, 2);

                Ok((Op::GetMember { key, call, discard }, node.identifier))
            }
            NodeKind::Index(node) => {
                let reference = Access {
                    reference: true,
                    discard: false,
                    optional: node.optional,
                };

                self.compile_index(node.base, node.index, false, reference)?;
                self.emit_optional_check(callee);

                Ok((
                    Op::Call {
                        arguments: count,
                        discard,
                    },
                    callee,
                ))
            }
            NodeKind::Identifier(_) => {
                let reference = Access {
                    reference: true,
                    ..Access::default()
                };

                self.compile_identifier(callee, reference);
                self.emit_optional_check(callee);

                Ok((
                    Op::Call {
                        arguments: count,
                        discard,
                    },
                    callee,
                ))
            }
            _ => {
                self.compile_expression(callee)?;
                self.emit_optional_check(callee);

                Ok((
                    Op::Call {
                        arguments: count,
                        discard,
                    },
                    callee,
                ))
            }
        }
    }

    fn emit_optional_method_check(&mut self, at: NodeId, values: u8) {
        let end = self
            .chains
            .last()
            .map(|chain| chain.end)
            .expect("a `?.` call is compiled in its chain");
        let present = self.create_label();

        self.emit_null_check(at);
        self.jump(Self::create_jump_if_false(), present, at);

        for _ in 0..values {
            self.emit(Op::Pop, at);
        }

        self.push(Value::Null, at);
        self.jump(Op::Jump(0), end, at);
        self.set_label(present);
        self.emit(Op::Pop, at);
    }

    fn compile_ternary(
        &mut self,
        id: NodeId,
        condition: NodeId,
        then_branch: NodeId,
        else_branch: NodeId,
    ) -> Result {
        let otherwise = self.create_label();
        let end = self.create_label();

        self.compile_expression(condition)?;
        self.jump(Self::create_jump_if_false(), otherwise, id);
        self.compile_expression(then_branch)?;
        self.jump(Op::Jump(0), end, id);
        self.set_label(otherwise);
        self.compile_expression(else_branch)?;
        self.set_label(end);

        Ok(())
    }

    fn compile_coalesce(&mut self, id: NodeId, left: NodeId, right: NodeId) -> Result {
        let end = self.create_label();

        self.compile_expression(left)?;
        self.emit_null_check(id);
        self.jump(Self::create_jump_if_false(), end, id);
        self.emit(Op::Pop, id);
        self.compile_expression(right)?;
        self.set_label(end);

        Ok(())
    }

    fn emit_null_check(&mut self, at: NodeId) {
        self.emit(Op::Duplicate(1), at);
        self.push(Value::Null, at);
        self.emit(Op::new_binary(Operator::from(BinaryOp::Equal)), at);
    }

    fn emit_optional_check(&mut self, at: NodeId) {
        let end = self
            .chains
            .last()
            .map(|chain| chain.end)
            .expect("a `?.` link is compiled in its chain");
        let jump = Op::JumpIf {
            target: 0,
            when: Truthy::True,
            push_condition: false,
        };

        self.emit_null_check(at);
        self.jump(jump, end, at);
    }

    pub(crate) fn find_chain_links(&self, id: NodeId) -> Option<Vec<NodeId>> {
        if self
            .chains
            .last()
            .is_some_and(|chain| chain.links.contains(&id))
        {
            return None;
        }

        let mut links = vec![id];
        let mut current = match self.kind(id) {
            NodeKind::Unary(node) if node.operator == UnaryOp::AddressOf => node.argument,
            _ => id,
        };
        let mut optional = false;

        loop {
            let (base, link_optional) = match self.kind(current) {
                NodeKind::Member(node) => (node.base, node.optional),
                NodeKind::Index(node) => (node.base, node.optional),
                NodeKind::Slice(node) => (node.base, node.optional),
                NodeKind::Call(node) => (node.base, node.optional),
                _ => break,
            };

            links.push(current);
            optional |= link_optional;
            current = base;
        }

        optional.then_some(links)
    }

    pub(crate) fn compile_optional_chain(
        &mut self,
        links: Vec<NodeId>,
        compile: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        let end = self.create_label();

        self.chains.push(OptionalChain { end, links });

        let result = compile(self);

        self.chains.pop();
        self.set_label(end);

        result
    }
}
