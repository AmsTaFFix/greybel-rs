use greybel_symbols::contextual_keywords::{
    CLASS, CONSTRUCTOR, CREATE, EXTENDS, IMPLEMENTS, PRIVATE, STATIC,
};
use greybel_symbols::names::{CLASS_ID, CLASS_ID_FIELD, SELF, SUPER};
use rustc_hash::FxHashSet;

use super::Export;
use crate::ast::{
    AstNode, DescendantIter, DumpContext, NodeFieldContainer, NodeId, NodeKind, NodeList,
    NodeStore, TextSpan,
};
use crate::diagnostics::GreybelDiagnostic;
use crate::error::ParseResult;
use crate::lexer::{Keyword, Lexer, Punct};
use crate::parser::{Expectation, ExprContext, KeywordStatement, Parser, PendingBlock};
use crate::position::Span;
use crate::syntax::{
    Assignment, Call, Function, Identifier, IdentifierKind, If, IfClause, IfClauseKind,
    InvalidCodeExpression, Literal, LiteralValue, Map, Member, Parenthesis, Return, Unary, UnaryOp,
    UnknownExpression,
};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Class {
    #[child]
    pub statements: NodeList,
    pub name: NodeId,
    pub base: Option<NodeId>,
    pub implements: Vec<Span>,
    pub members: Vec<ClassMember>,
    pub body: NodeList,
    pub constructor: Option<WrittenConstructor>,
    pub is_anonymous: bool,
    pub has_export: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClassForm {
    is_anonymous: bool,
    has_export: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassMember {
    pub assignment: NodeId,
    pub private: bool,
    pub is_static: bool,
    pub method: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenConstructor {
    pub function: NodeId,
    pub body: NodeList,
    pub self_returns: Vec<NodeId>,
}

impl AstNode for Class {
    fn type_name(&self) -> &'static str {
        "ClassStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!(
            "ClassStatement[{}][\n{}\n]",
            ctx.location(),
            ctx.block(self.statements)
        )
    }
}

impl Class {
    pub(crate) fn open(parser: &mut Parser<'_>, export: Option<Span>) -> ParseResult<()> {
        let start = export.unwrap_or_else(|| parser.token().span());

        parser.advance()?;

        let name = parser.parse_expr_with(
            None,
            ExprContext {
                is_lvalue: true,
                statement_start: false,
            },
        )?;

        if !matches!(parser.stream.nodes.get(name).kind, NodeKind::Identifier(_)) {
            let span = parser.stream.nodes.get(name).span;

            parser.report_at(GreybelDiagnostic::ClassName, span)?;
        }

        Self::open_body(
            parser,
            start,
            name,
            ClassForm {
                is_anonymous: false,
                has_export: export.is_some(),
            },
        )
    }

    pub(crate) fn open_anonymous(parser: &mut Parser<'_>, export: Option<Span>) -> ParseResult<()> {
        let start = export.unwrap_or_else(|| parser.token().span());
        let target = parser.parse_expr_with(
            None,
            ExprContext {
                is_lvalue: true,
                statement_start: false,
            },
        )?;

        Assignment::check_target(parser, target)?;

        let is_name = matches!(
            parser.stream.nodes.get(target).kind,
            NodeKind::Identifier(_)
        );

        if export.is_some() && !is_name {
            let span = parser.span_from(&start);

            parser.raise_at(GreybelDiagnostic::ExportWithoutAssignment, span)?;
        }

        parser.require(Expectation::Punct(Punct::Assign), None)?;

        if !Self::is_at_word(parser, CLASS) {
            let span = parser.token().span();

            return parser.raise_at(GreybelDiagnostic::ClassExpression, span);
        }

        parser.advance()?;

        Self::open_body(
            parser,
            start,
            target,
            ClassForm {
                is_anonymous: true,
                has_export: export.is_some() && is_name,
            },
        )
    }

    pub(crate) fn is_at_expression(parser: &Parser<'_>) -> bool {
        if !Self::is_at_word(parser, CLASS) {
            return false;
        }

        let after =
            parser.source()[parser.token().span().end as usize..].trim_start_matches([' ', '\t']);
        let is_word = |word: &str| {
            after.strip_prefix(word).is_some_and(|tail| {
                !tail
                    .bytes()
                    .next()
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            })
        };

        after.is_empty()
            || after.starts_with(['\n', '\r'])
            || after.starts_with("//")
            || is_word(EXTENDS)
            || is_word(IMPLEMENTS)
    }

    fn open_body(
        parser: &mut Parser<'_>,
        start: Span,
        name: NodeId,
        form: ClassForm,
    ) -> ParseResult<()> {
        let base = if Self::is_at_word(parser, EXTENDS) {
            parser.advance()?;

            Some(parser.parse_expr(None)?)
        } else {
            None
        };
        let mut implements = Vec::new();

        if Self::is_at_word(parser, IMPLEMENTS) {
            parser.advance()?;

            loop {
                if parser.token().as_identifier().is_none() {
                    let span = parser.token().span();

                    parser.raise_at(GreybelDiagnostic::ImplementsName, span)?;

                    break;
                }

                implements.push(parser.token().span());
                parser.advance()?;

                if !parser.consume(Expectation::Punct(Punct::Comma))? {
                    break;
                }
            }
        }

        let header = parser.span_from(&start);
        let node = parser.alloc(
            Class {
                statements: NodeList::EMPTY,
                name,
                base,
                implements: implements.clone(),
                members: Vec::new(),
                body: NodeList::EMPTY,
                constructor: None,
                is_anonymous: form.is_anonymous,
                has_export: form.has_export,
            },
            start.open(),
        );

        parser.attach_pending_comments(node);
        parser.stream.blocks.push(PendingClass {
            node,
            header,
            name,
            base,
            implements,
            form,
            names: FxHashSet::default(),
            private_names: FxHashSet::default(),
            static_names: FxHashSet::default(),
            methods: FxHashSet::default(),
            body: Vec::new(),
        });

        Ok(())
    }

    pub(crate) fn parse_member(parser: &mut Parser<'_>) -> ParseResult<()> {
        let (mut private, mut is_static) = (false, false);

        loop {
            if !private && Self::is_at_word(parser, PRIVATE) && Self::has_following_name(parser) {
                private = true;
            } else if !is_static
                && Self::is_at_word(parser, STATIC)
                && Self::has_following_name(parser)
            {
                is_static = true;
            } else {
                break;
            }

            parser.advance()?;
        }

        let start = parser.token().span();
        let Some(identifier) = parser.token().as_identifier().copied() else {
            return Self::reject_line(parser, start);
        };
        let name = identifier.name(parser.source()).to_owned();

        if let Some(id_name) = [CLASS_ID, CLASS_ID_FIELD]
            .into_iter()
            .find(|&id_name| id_name == name)
        {
            parser.report_at(GreybelDiagnostic::ClassIdMember { name: id_name }, start)?;
        }

        let after = parser.source()[start.end as usize..].trim_start_matches([' ', '\t']);
        let method = after.starts_with('(');
        let is_assignment = after.starts_with('=') && !after.starts_with("==");

        if !method && !is_assignment {
            return Self::reject_line(parser, start);
        }

        let Some(class) = parser.stream.blocks.top_mut_as::<PendingClass>() else {
            return Ok(());
        };
        let is_new = class.names.insert(name.clone());

        if private {
            class.private_names.insert(name.clone());
        }

        if is_static {
            class.static_names.insert(name.clone());
        }

        if method {
            class.methods.insert(name.clone());
        }

        if !is_new {
            parser.report_at(GreybelDiagnostic::DuplicateClassMember { name }, start)?;
        }

        let depth = parser.stream.blocks.depth();
        let variable = Identifier::parse(parser, IdentifierKind::Property)?;

        if method {
            let assignment = parser.alloc(InvalidCodeExpression, start.open());
            let function = Function::parse_method(parser, assignment)?;

            parser.stream.nodes.set_kind(
                assignment,
                Assignment {
                    variable,
                    init: function,
                    shorthand: false,
                    declaration: None,
                },
            );
            parser.emit_statement(depth, assignment, false);
        } else {
            let assignment = Assignment::parse(parser, variable, start)?;
            let is_closed = parser.stream.nodes.get(assignment).span.is_closed();

            parser.emit_statement(depth, assignment, is_closed);
        }

        Ok(())
    }

    fn reject_line(parser: &mut Parser<'_>, span: Span) -> ParseResult<()> {
        parser.raise_at(GreybelDiagnostic::ClassMember, span)?;

        while !(parser.token().is_eol() || parser.token().is_eof() || parser.token().is_comment()) {
            parser.advance()?;
        }

        Ok(())
    }

    fn is_at_word(parser: &Parser<'_>, word: &str) -> bool {
        parser
            .token()
            .as_identifier()
            .is_some_and(|identifier| identifier.name(parser.source()) == word)
    }

    fn has_following_name(parser: &Parser<'_>) -> bool {
        let span = parser.token().span();
        let after = &parser.source().as_bytes()[span.end as usize..];
        let whitespace_len = after
            .iter()
            .take_while(|&&byte| byte == b' ' || byte == b'\t')
            .count();

        whitespace_len > 0
            && after
                .get(whitespace_len)
                .is_some_and(|&byte| Lexer::is_identifier_start(byte))
    }
}

struct PendingClass {
    node: NodeId,
    header: Span,
    name: NodeId,
    base: Option<NodeId>,
    implements: Vec<Span>,
    form: ClassForm,
    names: FxHashSet<String>,
    private_names: FxHashSet<String>,
    static_names: FxHashSet<String>,
    methods: FxHashSet<String>,
    body: Vec<NodeId>,
}

impl PendingClass {
    fn member_name(nodes: &NodeStore, assignment: NodeId) -> Option<&str> {
        let NodeKind::Assignment(assignment) = &nodes.get(assignment).kind else {
            return None;
        };

        match &nodes.get(assignment.variable).kind {
            NodeKind::Identifier(identifier) => Some(nodes.resolve(identifier.name)),
            _ => None,
        }
    }

    fn is_instance_field(&self, name: &str) -> bool {
        !self.static_names.contains(name) && !self.methods.contains(name)
    }

    fn has_instance_fields(&self, nodes: &NodeStore) -> bool {
        self.body.iter().any(|&assignment| {
            Self::member_name(nodes, assignment).is_some_and(|name| self.is_instance_field(name))
        })
    }

    fn requires_constructor(&self, nodes: &NodeStore) -> bool {
        self.base.is_some() && !self.names.contains(CONSTRUCTOR) && self.has_instance_fields(nodes)
    }

    fn is_super_constructor(nodes: &NodeStore, id: NodeId) -> bool {
        let NodeKind::Member(member) = &nodes.get(id).kind else {
            return false;
        };
        let is_name = |id: NodeId, name: &str| match &nodes.get(id).kind {
            NodeKind::Identifier(identifier) => nodes.resolve(identifier.name) == name,
            _ => false,
        };

        is_name(member.base, SUPER) && is_name(member.identifier, CONSTRUCTOR)
    }

    fn super_call(nodes: &NodeStore, statement: NodeId) -> Option<NodeId> {
        let expression = match &nodes.get(statement).kind {
            NodeKind::CallStatement(node) => node.expression,
            _ => statement,
        };
        let callee = match &nodes.get(expression).kind {
            NodeKind::Call(call) => call.base,
            _ => expression,
        };

        Self::is_super_constructor(nodes, callee).then_some(callee)
    }

    fn misplaced_super_calls(&self, nodes: &NodeStore) -> Vec<Span> {
        if self.base.is_none() || !self.has_instance_fields(nodes) {
            return Vec::new();
        }

        let constructor = self.body.iter().find_map(|&assignment| {
            let NodeKind::Assignment(node) = &nodes.get(assignment).kind else {
                return None;
            };

            match &nodes.get(node.init).kind {
                NodeKind::Function(function)
                    if Self::member_name(nodes, assignment) == Some(CONSTRUCTOR) =>
                {
                    Some(nodes.list(function.body))
                }
                _ => None,
            }
        });
        let Some(statements) = constructor else {
            return Vec::new();
        };
        let first_call = statements
            .iter()
            .find_map(|&statement| Self::super_call(nodes, statement));
        let mut spans = Vec::new();

        for &statement in statements {
            let mut descendants = DescendantIter::new(nodes, statement);

            while let Some(id) = descendants.next() {
                if matches!(nodes.get(id).kind, NodeKind::Function(_)) {
                    descendants.skip_children();
                } else if Some(id) != first_call && Self::is_super_constructor(nodes, id) {
                    spans.push(nodes.get(id).span);
                }
            }
        }

        spans
    }

    fn identifier(parser: &mut Parser<'_>, name: &str, kind: IdentifierKind, at: u32) -> NodeId {
        let name = parser.stream.nodes.insert_atom(name);
        let identifier = parser.alloc(Identifier { name, kind }, Span::empty(at));

        if kind != IdentifierKind::Property {
            parser.scope_data_mut().namespaces.push(identifier);
        }

        identifier
    }

    fn instance_assignments(parser: &mut Parser<'_>, fields: &[NodeId], at: u32) -> Vec<NodeId> {
        for &assignment in fields {
            let NodeKind::Assignment(node) = parser.stream.nodes.get(assignment).kind.clone()
            else {
                continue;
            };
            let span = parser.stream.nodes.get(node.variable).span;
            let receiver = Self::identifier(parser, SELF, IdentifierKind::Variable, at);
            let target = parser.alloc(
                Member {
                    base: receiver,
                    identifier: node.variable,
                    optional: false,
                },
                span,
            );

            parser.stream.nodes.set_kind(
                assignment,
                Assignment {
                    variable: target,
                    ..node
                },
            );
            parser.scope_data_mut().definitions.push(assignment);
        }

        fields.to_vec()
    }

    fn return_self(parser: &mut Parser<'_>, at: u32) -> NodeId {
        let receiver = Self::identifier(parser, SELF, IdentifierKind::Variable, at);
        let statement = parser.alloc(
            Return {
                argument: Some(receiver),
            },
            Span::empty(at),
        );

        parser.scope_data_mut().return_statements.push(statement);

        statement
    }

    fn build_self_member(parser: &mut Parser<'_>, name: &str, at: u32) -> NodeId {
        let receiver = Self::identifier(parser, SELF, IdentifierKind::Variable, at);
        let identifier = Self::identifier(parser, name, IdentifierKind::Property, at);

        parser.alloc(
            Member {
                base: receiver,
                identifier,
                optional: false,
            },
            Span::empty(at),
        )
    }

    /// `if self.__classID then self.classID = self.__classID`
    fn build_class_id_prelude(parser: &mut Parser<'_>, at: u32) -> NodeId {
        let condition = Self::build_self_member(parser, CLASS_ID_FIELD, at);
        let variable = Self::build_self_member(parser, CLASS_ID, at);
        let init = Self::build_self_member(parser, CLASS_ID_FIELD, at);
        let assignment = parser.alloc(
            Assignment {
                variable,
                init,
                shorthand: false,
                declaration: None,
            },
            Span::empty(at),
        );

        parser.scope_data_mut().definitions.push(assignment);

        let body = parser.stream.nodes.push_list(&[assignment]);
        let clause = parser.alloc(
            IfClause {
                kind: IfClauseKind::If,
                shorthand: true,
                condition,
                body,
            },
            Span::empty(at),
        );
        let clauses = parser.stream.nodes.push_list(&[clause]);

        parser.alloc(
            If {
                shorthand: true,
                clauses,
            },
            Span::empty(at),
        )
    }

    /// `Name.__classID = "Name"`, or `null` for an anonymous class so that it doesn't inherit
    /// the ID of its base.
    fn build_class_id_assignment(&self, parser: &mut Parser<'_>) -> NodeId {
        let at = self.header.start;
        let owner = parser.stream.nodes.clone_subtree(self.name);
        let identifier = Self::identifier(parser, CLASS_ID_FIELD, IdentifierKind::Property, at);
        let variable = parser.alloc(
            Member {
                base: owner,
                identifier,
                optional: false,
            },
            Span::empty(at),
        );
        let (value, span) = if self.form.is_anonymous {
            (LiteralValue::Nil, Span::empty(at))
        } else {
            let span = parser.stream.nodes.get(self.name).span;

            (LiteralValue::String(TextSpan::new(span)), span)
        };
        let init = parser.alloc(
            Literal {
                value,
                has_negation: false,
            },
            span,
        );
        let assignment = parser.alloc(
            Assignment {
                variable,
                init,
                shorthand: false,
                declaration: None,
            },
            Span::empty(at),
        );

        parser.scope_data_mut().definitions.push(assignment);

        assignment
    }

    fn extend_constructor(
        parser: &mut Parser<'_>,
        function: NodeId,
        fields: &[NodeId],
    ) -> WrittenConstructor {
        let NodeKind::Function(node) = parser.stream.nodes.get(function).kind.clone() else {
            unreachable!("the constructor is a function");
        };
        let start = parser.stream.nodes.get(function).span.start;
        let end = parser.stream.nodes.get(function).span.end;

        parser.resume_scope(function);

        let prelude = Self::build_class_id_prelude(parser, start);
        let fields = Self::instance_assignments(parser, fields, start);
        let returns = parser.scope_data_mut().return_statements.clone();
        let mut self_returns = Vec::new();

        for statement in returns {
            if let NodeKind::Return(Return { argument: None }) =
                parser.stream.nodes.get(statement).kind
            {
                self_returns.push(statement);

                let at = parser.stream.nodes.get(statement).span.end;
                let receiver = Self::identifier(parser, SELF, IdentifierKind::Variable, at);

                parser.stream.nodes.set_kind(
                    statement,
                    Return {
                        argument: Some(receiver),
                    },
                );
            }
        }

        let statements = parser.stream.nodes.list(node.body).to_vec();
        let ends_with_return = statements
            .last()
            .is_some_and(|&last| matches!(parser.stream.nodes.get(last).kind, NodeKind::Return(_)));
        let field_index = statements
            .iter()
            .position(|&statement| Self::super_call(&parser.stream.nodes, statement).is_some())
            .map_or(0, |index| index + 1);
        let mut body = vec![prelude];

        body.extend_from_slice(&statements[..field_index]);
        body.extend(fields);
        body.extend_from_slice(&statements[field_index..]);

        if !ends_with_return {
            body.push(Self::return_self(parser, end));
        }

        parser.exit_scope();

        let body = parser.stream.nodes.push_list(&body);

        if let NodeKind::Function(node) = &mut parser.stream.nodes.get_mut(function).kind {
            node.body = body;
        }

        WrittenConstructor {
            function,
            body: node.body,
            self_returns,
        }
    }

    fn generated_constructor(&self, parser: &mut Parser<'_>, fields: &[NodeId], at: u32) -> NodeId {
        let assignment = parser.alloc(InvalidCodeExpression, Span::empty(at));
        let function = parser.alloc(
            Function {
                assignment: Some(assignment),
                ..Function::default()
            },
            Span::empty(at),
        );

        parser.enter_scope(function);

        let mut body = vec![Self::build_class_id_prelude(parser, at)];

        body.extend(Self::instance_assignments(parser, fields, at));
        body.push(Self::return_self(parser, at));
        parser.exit_scope();

        let body = parser.stream.nodes.push_list(&body);

        if let NodeKind::Function(node) = &mut parser.stream.nodes.get_mut(function).kind {
            node.body = body;
        }

        let owner = parser.stream.nodes.clone_subtree(self.name);
        let name_start = parser.stream.nodes.get(self.name).span.start;
        let identifier =
            Self::identifier(parser, CONSTRUCTOR, IdentifierKind::Property, name_start);
        let variable = parser.alloc(
            Member {
                base: owner,
                identifier,
                optional: false,
            },
            Span::empty(at),
        );

        parser.stream.nodes.set_kind(
            assignment,
            Assignment {
                variable,
                init: function,
                shorthand: false,
                declaration: None,
            },
        );
        parser.scope_data_mut().definitions.push(assignment);

        assignment
    }
}

impl PendingClass {
    fn create_parameters(
        parser: &mut Parser<'_>,
        constructor: Option<NodeId>,
    ) -> (Vec<NodeId>, Vec<NodeId>) {
        let constructor_parameters = constructor
            .map(
                |constructor| match &parser.stream.nodes.get(constructor).kind {
                    NodeKind::Function(node) => parser.stream.nodes.list(node.parameters).to_vec(),
                    _ => Vec::new(),
                },
            )
            .unwrap_or_default();
        let mut parameters = Vec::new();
        let mut arguments = Vec::new();

        for parameter in constructor_parameters {
            let copy = parser.stream.nodes.clone_subtree(parameter);
            let default = match &parser.stream.nodes.get(copy).kind {
                NodeKind::Assignment(node) => Some(node.variable),
                _ => None,
            };
            let identifier = match default {
                Some(variable) => {
                    parser.scope_data_mut().definitions.push(copy);

                    variable
                }
                _ => {
                    let span = parser.stream.nodes.get(copy).span;
                    let unknown_expression = parser.alloc(UnknownExpression, span);
                    let definition = parser.alloc(
                        Assignment {
                            variable: copy,
                            init: unknown_expression,
                            shorthand: false,
                            declaration: None,
                        },
                        span,
                    );

                    parser.scope_data_mut().definitions.push(definition);

                    copy
                }
            };
            let NodeKind::Identifier(name) = parser.stream.nodes.get(identifier).kind.clone()
            else {
                continue;
            };
            let span = parser.stream.nodes.get(identifier).span;

            parser.scope_data_mut().namespaces.push(identifier);

            let read = parser.alloc(
                Identifier {
                    name: name.name,
                    kind: IdentifierKind::Variable,
                },
                span,
            );

            parser.scope_data_mut().namespaces.push(read);
            arguments.push(parser.alloc(
                Unary {
                    operator: UnaryOp::AddressOf,
                    argument: read,
                },
                span,
            ));
            parameters.push(copy);
        }

        (parameters, arguments)
    }

    fn create(&self, parser: &mut Parser<'_>, constructor: Option<NodeId>, at: u32) -> NodeId {
        let assignment = parser.alloc(InvalidCodeExpression, Span::empty(at));
        let function = parser.alloc(
            Function {
                assignment: Some(assignment),
                ..Function::default()
            },
            Span::empty(at),
        );

        parser.enter_scope(function);

        let (parameters, arguments) = Self::create_parameters(parser, constructor);
        let receiver = Self::identifier(parser, SELF, IdentifierKind::Variable, at);
        let instance = parser.alloc(
            Unary {
                operator: UnaryOp::New,
                argument: receiver,
            },
            Span::empty(at),
        );
        let value = if constructor.is_some() {
            let base = parser.alloc(
                Parenthesis {
                    expression: instance,
                },
                Span::empty(at),
            );
            let identifier = Self::identifier(parser, CONSTRUCTOR, IdentifierKind::Property, at);
            let method = parser.alloc(
                Member {
                    base,
                    identifier,
                    optional: false,
                },
                Span::empty(at),
            );
            let arguments = parser.stream.nodes.push_list(&arguments);

            parser.alloc(
                Call {
                    base: method,
                    arguments,
                    optional: false,
                },
                Span::empty(at),
            )
        } else {
            instance
        };
        let statement = parser.alloc(
            Return {
                argument: Some(value),
            },
            Span::empty(at),
        );

        parser.scope_data_mut().return_statements.push(statement);
        parser.exit_scope();

        let parameters = parser.stream.nodes.push_list(&parameters);
        let body = parser.stream.nodes.push_list(&[statement]);

        if let NodeKind::Function(node) = &mut parser.stream.nodes.get_mut(function).kind {
            node.parameters = parameters;
            node.body = body;
        }

        let owner = parser.stream.nodes.clone_subtree(self.name);
        let name_start = parser.stream.nodes.get(self.name).span.start;
        let identifier = Self::identifier(parser, CREATE, IdentifierKind::Property, name_start);
        let variable = parser.alloc(
            Member {
                base: owner,
                identifier,
                optional: false,
            },
            Span::empty(at),
        );

        parser.stream.nodes.set_kind(
            assignment,
            Assignment {
                variable,
                init: function,
                shorthand: false,
                declaration: None,
            },
        );
        parser.scope_data_mut().definitions.push(assignment);

        assignment
    }
}

impl PendingClass {
    fn head(&self, parser: &mut Parser<'_>) -> NodeId {
        let header = self.header;
        let init = match self.base {
            Some(argument) => {
                let span = parser.stream.nodes.get(argument).span;

                parser.alloc(
                    Unary {
                        operator: UnaryOp::New,
                        argument,
                    },
                    span,
                )
            }
            None => parser.alloc(
                Map {
                    fields: NodeList::EMPTY,
                },
                Span::empty(header.start),
            ),
        };
        let head = parser.alloc(
            Assignment {
                variable: self.name,
                init,
                shorthand: false,
                declaration: None,
            },
            header,
        );

        parser.scope_data_mut().definitions.push(head);

        head
    }
}

impl PendingBlock for PendingClass {
    fn body_mut(&mut self) -> &mut Vec<NodeId> {
        &mut self.body
    }

    fn name(&self) -> &'static str {
        "class"
    }

    fn start(&self, nodes: &NodeStore) -> u32 {
        nodes.get(self.node).span.start
    }

    fn complete(self: Box<Self>, parser: &mut Parser<'_>, end: &Span) {
        let head = self.head(parser);
        let mut statements = vec![head, self.build_class_id_assignment(parser)];
        let mut members = Vec::new();
        let mut fields = Vec::new();
        let mut constructor = None;

        for &assignment in &self.body {
            let NodeKind::Assignment(node) = parser.stream.nodes.get(assignment).kind.clone()
            else {
                continue;
            };
            let name = Self::member_name(&parser.stream.nodes, assignment)
                .unwrap_or_default()
                .to_owned();
            let member = ClassMember {
                assignment,
                private: self.private_names.contains(&name),
                is_static: self.static_names.contains(&name),
                method: self.methods.contains(&name),
            };

            members.push(member);

            if self.is_instance_field(&name) {
                fields.push(assignment);

                continue;
            }

            let at = parser.stream.nodes.get(node.variable).span;
            let owner = parser.stream.nodes.clone_subtree(self.name);
            let target = parser.alloc(
                Member {
                    base: owner,
                    identifier: node.variable,
                    optional: false,
                },
                at,
            );

            parser.stream.nodes.set_kind(
                assignment,
                Assignment {
                    variable: target,
                    ..node
                },
            );

            let is_function = matches!(
                parser.stream.nodes.get(node.init).kind,
                NodeKind::Function(_)
            );

            if name == CONSTRUCTOR && is_function {
                constructor = Some(node.init);
            }

            statements.push(assignment);
        }

        let written_constructor = match constructor {
            Some(function) => Some(Self::extend_constructor(parser, function, &fields)),
            None if !fields.is_empty() || self.base.is_none() => {
                let assignment = self.generated_constructor(parser, &fields, end.start);

                if let NodeKind::Assignment(node) = &parser.stream.nodes.get(assignment).kind {
                    constructor = Some(node.init);
                }

                statements.push(assignment);

                None
            }
            None => None,
        };

        if !self.names.contains(CREATE) && (constructor.is_some() || self.base.is_none()) {
            statements.push(self.create(parser, constructor, end.start));
        }

        if self.form.has_export
            && matches!(
                parser.stream.nodes.get(self.name).kind,
                NodeKind::Identifier(_)
            )
        {
            let at = Span::empty(self.header.start);

            statements.push(Export::build_export_assignment(parser, self.name, at));
        }

        let statements = parser.stream.nodes.push_list(&statements);
        let body = parser.stream.nodes.push_list(&self.body);

        parser.stream.nodes.close(self.node, end);
        parser.stream.nodes.set_kind(
            self.node,
            Class {
                statements,
                name: self.name,
                base: self.base,
                implements: self.implements,
                members,
                body,
                constructor: written_constructor,
                is_anonymous: self.form.is_anonymous,
                has_export: self.form.has_export,
            },
        );
        parser.register_line_item(self.node);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EndClassRule;

impl KeywordStatement for EndClassRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::EndClass]
    }

    fn parse(&self, parser: &mut Parser<'_>, _keyword: Keyword) -> ParseResult<()> {
        parser.parse_block_end(|parser| {
            let Some((node, requires_constructor, misplaced_super_calls)) = parser
                .stream
                .blocks
                .top_mut_as::<PendingClass>()
                .map(|class| {
                    (
                        class.node,
                        class.requires_constructor(&parser.stream.nodes),
                        class.misplaced_super_calls(&parser.stream.nodes),
                    )
                })
            else {
                return parser.raise_missing_starter(Keyword::EndClass.as_str());
            };
            let end = parser.prev().span();

            for span in misplaced_super_calls {
                parser.report_at(GreybelDiagnostic::SuperCallPlacement, span)?;
            }

            if requires_constructor {
                let span = parser.stream.nodes.get(node).span.start;

                parser.report_at(
                    GreybelDiagnostic::InstanceFieldsWithoutConstructor,
                    Span::new(span, end.end),
                )?;
            }

            parser.complete_top_block(&end);
            parser.stream.blocks.push_statement(node);

            Ok(())
        })
    }
}

impl Parser<'_> {
    #[must_use]
    pub(crate) fn is_in_class(&self) -> bool {
        self.stream.blocks.is_top::<PendingClass>()
    }
}
