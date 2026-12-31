use greybel_symbols::contextual_keywords::TYPE;

use crate::ast::{NodeFieldContainer, TextSpan};
use crate::diagnostics::GreybelDiagnostic;
use crate::parser::KeywordStatement;
use crate::{AstNode, DumpContext, Keyword, ParseResult, Parser};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Include {
    pub path: TextSpan,
    pub type_only: bool,
    pub is_once: bool,
    pub has_comment_prefix: bool,
}

impl Include {
    #[must_use]
    pub fn keyword(&self) -> Keyword {
        match (self.is_once, self.has_comment_prefix) {
            (false, false) => Keyword::Include,
            (false, true) => Keyword::IncludeWithComment,
            (true, false) => Keyword::IncludeOnce,
            (true, true) => Keyword::IncludeOnceWithComment,
        }
    }
}

impl AstNode for Include {
    fn type_name(&self) -> &'static str {
        "FeatureIncludeExpression"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let type_name = self.type_name();
        let tag = if self.type_only { ", typeOnly" } else { "" };
        let once = if self.is_once { ", once" } else { "" };

        format!(
            "{type_name}[{}][path = {}{tag}{once}]",
            ctx.location(),
            ctx.read(self.path)
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct IncludeRule;

impl KeywordStatement for IncludeRule {
    fn keywords(&self) -> &[Keyword] {
        &[
            Keyword::Include,
            Keyword::IncludeWithComment,
            Keyword::IncludeOnce,
            Keyword::IncludeOnceWithComment,
        ]
    }

    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()> {
        parser.advance()?;

        let start = parser.prev().span();
        let is_once = matches!(
            keyword,
            Keyword::IncludeOnce | Keyword::IncludeOnceWithComment
        );
        let has_comment_prefix = matches!(
            keyword,
            Keyword::IncludeWithComment | Keyword::IncludeOnceWithComment
        );
        let type_only = parser
            .token()
            .as_identifier()
            .map(|token| token.name(parser.source()))
            == Some(TYPE);

        if type_only {
            if is_once {
                parser.raise_at(GreybelDiagnostic::TypeIncludeOnce, parser.token().span())?;
            }

            parser.advance()?;
        }

        let path = parser.parse_directive_path()?;
        let item = parser.alloc(
            Include {
                path,
                type_only: type_only && !is_once,
                is_once,
                has_comment_prefix,
            },
            parser.span_from(&start),
        );

        parser
            .stream
            .chunk_data_mut()
            .current_mut()
            .includes
            .push(item);

        parser.emit_directive(item)
    }
}
