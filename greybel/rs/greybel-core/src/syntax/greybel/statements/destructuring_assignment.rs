use greybel_symbols::contextual_keywords::AS;

use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId, NodeKind, NodeList, TextSpan};
use crate::error::ParseResult;
use crate::lexer::Punct;
use crate::parser::{Expectation, Parser};
use crate::position::Span;
use crate::syntax::{
    Assignment, Binary, BinaryOp, Call, ElseClause, EmptyExpression, Identifier, IdentifierKind,
    If, IfClause, IfClauseKind, Index, Literal, LiteralValue, Logical, LogicalOp, Member, Slice,
    Unary, UnaryOp,
};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct DestructuringAssignment {
    #[child]
    pub statements: NodeList,
}

impl AstNode for DestructuringAssignment {
    fn type_name(&self) -> &'static str {
        "DestructuringAssignmentStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!(
            "DestructuringAssignmentStatement[{}][\n{}\n]",
            ctx.location(),
            ctx.block(self.statements)
        )
    }
}

pub(crate) enum DestructuringTarget {
    List(Vec<ListElement>),
    Map(Vec<MapElement>),
}

pub(crate) enum ElementTarget {
    Name(NodeId),
    Pattern(DestructuringTarget),
}

pub(crate) struct ListElement {
    target: ElementTarget,
    default: Option<NodeId>,
    remainder: bool,
    span: Span,
}

pub(crate) struct MapElement {
    key: NodeId,
    target: ElementTarget,
    default: Option<NodeId>,
    span: Span,
}

impl DestructuringAssignment {
    pub const TEMPORARY_PREFIX: &'static str = "__d";

    #[must_use]
    pub fn is_at(source: &str, start: u32) -> bool {
        let bytes = source.as_bytes();
        let mut depth = 0_usize;
        let mut index = start as usize;

        while index < bytes.len() {
            match bytes[index] {
                b'[' | b'{' | b'(' => depth += 1,
                b']' | b'}' | b')' => {
                    depth = depth.saturating_sub(1);

                    if depth == 0 {
                        let after = source[index + 1..].trim_start_matches([' ', '\t']);

                        return after.starts_with('=') && !after.starts_with("==");
                    }
                }
                b'"' => {
                    index += 1;

                    while index < bytes.len() && bytes[index] != b'"' {
                        index += 1;
                    }
                }
                b'\n' | b'\r' => return false,
                _ => {}
            }

            index += 1;
        }

        false
    }

    pub(crate) fn parse(parser: &mut Parser<'_>) -> ParseResult<NodeId> {
        let start = parser.token().span();
        let target = Self::parse_target(parser)?;

        parser.require(Expectation::Punct(Punct::Assign), Some(start.start))?;

        let value = parser.parse_expr(None)?;
        let span = parser.span_from(&start);
        let statements = DestructuringExpansion::expand(parser, &target, value, span.start)?;
        let statements = parser.stream.nodes.push_list(&statements);

        Ok(parser.alloc(DestructuringAssignment { statements }, span))
    }

    pub(crate) fn parse_target(parser: &mut Parser<'_>) -> ParseResult<DestructuringTarget> {
        if parser.token().is_punct(Punct::LBrace) {
            return Self::parse_map_target(parser);
        }

        let start = parser.token().span();
        let mut elements = Vec::new();

        parser.require(Expectation::Punct(Punct::LBracket), Some(start.start))?;

        while !parser.token().is_punct(Punct::RBracket) && !parser.token().is_eol() {
            let element_start = parser.token().span();
            let remainder = parser.consume(Expectation::Punct(Punct::Ellipsis))?;
            let target = Self::parse_element_target(parser)?;
            let default = Self::parse_default(parser)?;

            elements.push(ListElement {
                target,
                default,
                remainder,
                span: parser.span_from(&element_start),
            });

            if !parser.consume(Expectation::Punct(Punct::Comma))? {
                break;
            }
        }

        parser.require(Expectation::Punct(Punct::RBracket), Some(start.start))?;

        Ok(DestructuringTarget::List(elements))
    }

    fn parse_map_target(parser: &mut Parser<'_>) -> ParseResult<DestructuringTarget> {
        let start = parser.token().span();
        let mut elements = Vec::new();

        parser.require(Expectation::Punct(Punct::LBrace), Some(start.start))?;

        while !parser.token().is_punct(Punct::RBrace) && !parser.token().is_eol() {
            let element_start = parser.token().span();
            let has_alias =
                parser.token().as_identifier().is_some() && Self::is_word_after(parser, AS);
            let (key, target) = if has_alias {
                let key = Identifier::parse(parser, IdentifierKind::Property)?;

                parser.advance()?;

                (key, Self::parse_element_target(parser)?)
            } else {
                let target = Identifier::parse(parser, IdentifierKind::Variable)?;
                let key = parser.stream.nodes.clone_subtree(target);

                if let NodeKind::Identifier(identifier) = &mut parser.stream.nodes.get_mut(key).kind
                {
                    identifier.kind = IdentifierKind::Property;
                }

                (key, ElementTarget::Name(target))
            };
            let default = Self::parse_default(parser)?;

            elements.push(MapElement {
                key,
                target,
                default,
                span: parser.span_from(&element_start),
            });

            if !parser.consume(Expectation::Punct(Punct::Comma))? {
                break;
            }
        }

        parser.require(Expectation::Punct(Punct::RBrace), Some(start.start))?;

        Ok(DestructuringTarget::Map(elements))
    }

    fn parse_element_target(parser: &mut Parser<'_>) -> ParseResult<ElementTarget> {
        if parser.token().is_punct(Punct::LBracket) || parser.token().is_punct(Punct::LBrace) {
            return Ok(ElementTarget::Pattern(Self::parse_target(parser)?));
        }

        Ok(ElementTarget::Name(Identifier::parse(
            parser,
            IdentifierKind::Variable,
        )?))
    }

    fn parse_default(parser: &mut Parser<'_>) -> ParseResult<Option<NodeId>> {
        if !parser.consume(Expectation::Punct(Punct::Assign))? {
            return Ok(None);
        }

        Ok(Some(parser.parse_expr(None)?))
    }

    fn is_word_after(parser: &Parser<'_>, word: &str) -> bool {
        let after = &parser.source()[parser.token().span().end as usize..];
        let after = after.trim_start_matches([' ', '\t']);

        after.strip_prefix(word).is_some_and(|remainder| {
            remainder.starts_with([' ', '\t']) || remainder.starts_with(['[', '{'])
        })
    }
}

pub(crate) struct DestructuringExpansion<'p, 'src> {
    parser: &'p mut Parser<'src>,
    statements: Vec<NodeId>,
    depth: usize,
    origin: u32,
}

impl<'p, 'src> DestructuringExpansion<'p, 'src> {
    pub(crate) fn expand(
        parser: &'p mut Parser<'src>,
        target: &DestructuringTarget,
        value: NodeId,
        origin: u32,
    ) -> ParseResult<Vec<NodeId>> {
        let mut expansion = Self {
            parser,
            statements: Vec::new(),
            depth: 0,
            origin,
        };

        expansion.eval(target, value)?;

        Ok(expansion.statements)
    }

    fn eval(&mut self, target: &DestructuringTarget, value: NodeId) -> ParseResult<()> {
        let base = if matches!(
            self.parser.stream.nodes.get(value).kind,
            NodeKind::Identifier(_)
        ) {
            value
        } else {
            let temporary = self.temporary();
            let span = self.parser.stream.nodes.get(value).span;
            let assignment = self.assignment(temporary, value, span);

            self.statements.push(assignment);

            temporary
        };

        match target {
            DestructuringTarget::List(elements) => {
                for (position, element) in elements.iter().enumerate() {
                    let value = self.list_element(base, position, element);
                    let presence_check = element.default.map(|_| {
                        let base = self.copy(base);
                        let length = self.member(base, "len");
                        let index = self.number(position);

                        self.parser.alloc(
                            Binary {
                                operator: BinaryOp::Greater,
                                left: length,
                                right: index,
                            },
                            element.span,
                        )
                    });

                    self.bind(
                        &element.target,
                        value,
                        element.default,
                        presence_check,
                        element.span,
                    )?;
                }
            }
            DestructuringTarget::Map(elements) => {
                for element in elements {
                    let base_copy = self.copy(base);
                    let key = self.parser.stream.nodes.clone_subtree(element.key);
                    let entry = self.parser.alloc(
                        Member {
                            base: base_copy,
                            identifier: key,
                            optional: false,
                        },
                        element.span,
                    );
                    let value = self.reference(entry, element.span);
                    let presence_check = element.default.map(|_| {
                        let base = self.copy(base);
                        let has_index = self.member(base, "hasIndex");
                        let key_span = self.parser.stream.nodes.get(element.key).span;
                        let name = self.parser.alloc(
                            Literal {
                                value: LiteralValue::String(TextSpan::new(key_span)),
                                has_negation: false,
                            },
                            key_span,
                        );
                        let arguments = self.parser.stream.nodes.push_list(&[name]);

                        self.parser.alloc(
                            Call {
                                base: has_index,
                                arguments,
                                optional: false,
                            },
                            element.span,
                        )
                    });

                    self.bind(
                        &element.target,
                        value,
                        element.default,
                        presence_check,
                        element.span,
                    )?;
                }
            }
        }

        Ok(())
    }

    fn bind(
        &mut self,
        target: &ElementTarget,
        value: NodeId,
        default: Option<NodeId>,
        presence_check: Option<NodeId>,
        span: Span,
    ) -> ParseResult<()> {
        let name = match target {
            ElementTarget::Name(name) => *name,
            ElementTarget::Pattern(target) => {
                self.depth += 1;
                self.eval(target, value)?;
                self.depth -= 1;

                return Ok(());
            }
        };

        let (Some(default), Some(presence_check)) = (default, presence_check) else {
            let assignment = self.assignment(name, value, span);

            self.statements.push(assignment);

            return Ok(());
        };

        let value_copy = self.parser.stream.nodes.clone_subtree(value);
        let null = self.parser.alloc(
            Literal {
                value: LiteralValue::Nil,
                has_negation: false,
            },
            self.origin_span(),
        );
        let not_null = self.parser.alloc(
            Binary {
                operator: BinaryOp::NotEqual,
                left: value_copy,
                right: null,
            },
            span,
        );
        let condition = self.parser.alloc(
            Logical {
                operator: LogicalOp::And,
                left: presence_check,
                right: not_null,
            },
            span,
        );
        let fallback_name = self.parser.stream.nodes.clone_subtree(name);
        let value_assignment = self.assignment(name, value, span);
        let default_assignment = self.assignment(fallback_name, default, span);
        let then_body = self.parser.stream.nodes.push_list(&[value_assignment]);
        let else_body = self.parser.stream.nodes.push_list(&[default_assignment]);
        let clause = self.parser.alloc(
            IfClause {
                kind: IfClauseKind::If,
                shorthand: true,
                condition,
                body: then_body,
            },
            span,
        );
        let fallback = self.parser.alloc(
            ElseClause {
                shorthand: true,
                body: else_body,
            },
            span,
        );
        let clauses = self.parser.stream.nodes.push_list(&[clause, fallback]);
        let statement = self.parser.alloc(
            If {
                shorthand: true,
                clauses,
            },
            span,
        );

        self.statements.push(statement);

        Ok(())
    }

    fn assignment(&mut self, variable: NodeId, init: NodeId, span: Span) -> NodeId {
        let assignment = self.parser.alloc(
            Assignment {
                variable,
                init,
                shorthand: false,
                declaration: None,
            },
            span,
        );

        self.parser.scope_data_mut().definitions.push(assignment);

        assignment
    }

    fn reference(&mut self, argument: NodeId, span: Span) -> NodeId {
        self.parser.alloc(
            Unary {
                operator: UnaryOp::AddressOf,
                argument,
            },
            span,
        )
    }

    fn temporary(&mut self) -> NodeId {
        let text = format!(
            "{}{}",
            DestructuringAssignment::TEMPORARY_PREFIX,
            self.depth
        );
        let name = self.parser.stream.nodes.insert_atom(&text);
        let origin_span = self.origin_span();
        let identifier = self.parser.alloc(
            Identifier {
                name,
                kind: IdentifierKind::Variable,
            },
            origin_span,
        );

        self.parser.scope_data_mut().namespaces.push(identifier);

        identifier
    }

    fn list_element(&mut self, base: NodeId, position: usize, element: &ListElement) -> NodeId {
        let base = self.copy(base);
        let left = self.number(position);

        if element.remainder {
            let right = self.parser.alloc(EmptyExpression, self.origin_span());

            return self.parser.alloc(
                Slice {
                    base,
                    left,
                    right,
                    optional: false,
                },
                element.span,
            );
        }

        let index = self.parser.alloc(
            Index {
                base,
                index: left,
                is_statement_start: false,
                optional: false,
            },
            element.span,
        );

        self.reference(index, element.span)
    }

    fn copy(&mut self, node: NodeId) -> NodeId {
        self.parser.stream.nodes.clone_subtree(node)
    }

    fn member(&mut self, base: NodeId, name: &str) -> NodeId {
        let name = self.parser.stream.nodes.insert_atom(name);
        let origin_span = self.origin_span();
        let identifier = self.parser.alloc(
            Identifier {
                name,
                kind: IdentifierKind::Property,
            },
            origin_span,
        );

        self.parser.alloc(
            Member {
                base,
                identifier,
                optional: false,
            },
            origin_span,
        )
    }

    fn number(&mut self, value: usize) -> NodeId {
        let origin_span = self.origin_span();

        self.parser.alloc(
            Literal {
                value: LiteralValue::Number(f64::from(u32::try_from(value).unwrap_or(u32::MAX))),
                has_negation: false,
            },
            origin_span,
        )
    }

    fn origin_span(&self) -> Span {
        Span::empty(self.origin)
    }
}
