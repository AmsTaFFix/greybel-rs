use greybel_symbols::contextual_keywords::CLASS;
use greybel_symbols::names::{EXPORTS, MODULE};

use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId, NodeKind, NodeList};
use crate::diagnostics::GreybelDiagnostic;
use crate::dialect::SyntaxFeatures;
use crate::error::ParseResult;
use crate::parser::Parser;
use crate::position::Span;
use crate::syntax::greybel::Class;
use crate::syntax::{Assignment, Identifier, IdentifierKind, Member, Unary, UnaryOp};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Export {
    #[child]
    pub statements: NodeList,
    pub assignment: NodeId,
}

impl AstNode for Export {
    fn type_name(&self) -> &'static str {
        "ExportStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!(
            "ExportStatement[{}][\n{}\n]",
            ctx.location(),
            ctx.block(self.statements)
        )
    }
}

impl Export {
    /// Returns `None` when the export opens a class block, which completes at `end class`.
    pub(crate) fn parse(parser: &mut Parser<'_>) -> ParseResult<Option<NodeId>> {
        let start = parser.token().span();

        if parser.stream.blocks().depth() > 0 {
            parser.raise_at(GreybelDiagnostic::NestedExport, start)?;
        }

        parser.advance()?;

        if parser.grammar().allows(SyntaxFeatures::CLASSES) {
            if parser.is_at_named_statement(CLASS) {
                Class::open(parser, Some(start))?;

                return Ok(None);
            }

            if parser.is_at_anonymous_class() {
                Class::open_anonymous(parser, Some(start))?;

                return Ok(None);
            }
        }

        let assignment = parser.parse_assignment_statement()?;
        let variable = match &parser.stream.nodes.get(assignment).kind {
            NodeKind::Assignment(assignment) if !assignment.shorthand => Some(assignment.variable),
            _ => None,
        }
        .filter(|&variable| {
            matches!(
                parser.stream.nodes.get(variable).kind,
                NodeKind::Identifier(_)
            )
        });
        let span = parser.span_from(&start);
        let Some(variable) = variable else {
            parser.raise_at(GreybelDiagnostic::ExportWithoutAssignment, span)?;

            return Ok(Some(assignment));
        };
        let export_assignment =
            Self::build_export_assignment(parser, variable, Span::empty(start.start));
        let statements = parser
            .stream
            .nodes
            .push_list(&[assignment, export_assignment]);

        Ok(Some(parser.alloc(
            Export {
                statements,
                assignment,
            },
            span,
        )))
    }

    pub(crate) fn build_export_assignment(
        parser: &mut Parser<'_>,
        variable: NodeId,
        at: Span,
    ) -> NodeId {
        let exports = Self::exports(parser, at);
        let name_span = parser.stream.nodes.get(variable).span;
        let name = match &parser.stream.nodes.get(variable).kind {
            NodeKind::Identifier(identifier) => identifier.name,
            _ => unreachable!("the variable is an identifier"),
        };
        let key = parser.alloc(
            Identifier {
                name,
                kind: IdentifierKind::Property,
            },
            name_span,
        );
        let target = parser.alloc(
            Member {
                base: exports,
                identifier: key,
                optional: false,
            },
            name_span,
        );
        let value = parser.alloc(parser.stream.nodes.get(variable).kind.clone(), at);
        let reference = parser.alloc(
            Unary {
                operator: UnaryOp::AddressOf,
                argument: value,
            },
            at,
        );

        parser.alloc(
            Assignment {
                variable: target,
                init: reference,
                shorthand: false,
                declaration: None,
            },
            at,
        )
    }

    fn exports(parser: &mut Parser<'_>, at: Span) -> NodeId {
        let module = parser.stream.nodes.insert_atom(MODULE);
        let exports = parser.stream.nodes.insert_atom(EXPORTS);
        let base = parser.alloc(
            Identifier {
                name: module,
                kind: IdentifierKind::Variable,
            },
            at,
        );
        let identifier = parser.alloc(
            Identifier {
                name: exports,
                kind: IdentifierKind::Property,
            },
            at,
        );

        parser.alloc(
            Member {
                base,
                identifier,
                optional: false,
            },
            at,
        )
    }
}
