use greybel_core::highlight::{HighlightKind, Highlighter};
use greybel_core::{Parser, ParserOptions};
use meta_utils::{BaseType, Signature};

use crate::catalog::ApiCatalog;
use crate::protocol::{Highlight, Link, Token};

pub(crate) struct CodeHighlighter {
    general: Option<&'static Signature>,
}

impl CodeHighlighter {
    pub(crate) fn new(catalog: &ApiCatalog) -> Self {
        Self {
            general: catalog.container().signature(BaseType::General.as_str()),
        }
    }

    pub(crate) fn highlight_lines(&self, lines: &[String]) -> Vec<Token> {
        self.highlight_code(&lines.join("\n"))
    }

    pub(crate) fn highlight_code(&self, code: &str) -> Vec<Token> {
        let ast = Parser::new(code, ParserOptions::new(ApiCatalog::DIALECT))
            .parse_unsafe()
            .ast;
        let mut tokens = Vec::new();
        let mut end = 0;
        let mut after_dot = false;

        let is_library = |name: &str| greyscript_meta::is_api_function(name);

        for token in Highlighter::new(&ast)
            .with_library(&is_library)
            .tokens(ApiCatalog::DIALECT)
        {
            let (start, stop) = (token.span.start as usize, token.span.end as usize);

            if start < end || stop > code.len() || !code.is_char_boundary(start) {
                break;
            }

            Self::push(&mut tokens, &code[end..start], Highlight::Plain, None);

            let text = &code[start..stop];
            let highlight = match Self::highlight(token.kind) {
                Highlight::Name if token.library => Highlight::Library,
                highlight => highlight,
            };
            let link = (matches!(highlight, Highlight::Name | Highlight::Library) && !after_dot)
                .then(|| self.resolve_general_link(text))
                .flatten();

            Self::push(&mut tokens, text, highlight, link);
            if token.kind != HighlightKind::Comment {
                after_dot = text == ".";
            }

            end = stop;
        }

        Self::push(&mut tokens, &code[end..], Highlight::Plain, None);

        tokens
    }

    fn highlight(kind: HighlightKind) -> Highlight {
        match kind {
            HighlightKind::Keyword => Highlight::Keyword,
            HighlightKind::String => Highlight::String,
            HighlightKind::Number => Highlight::Number,
            HighlightKind::Constant => Highlight::Constant,
            HighlightKind::Comment => Highlight::Comment,
            HighlightKind::Variable
            | HighlightKind::Property
            | HighlightKind::Function
            | HighlightKind::Parameter => Highlight::Name,
            HighlightKind::Type => Highlight::Type,
            HighlightKind::Operator | HighlightKind::Punctuator => Highlight::Operator,
        }
    }

    fn resolve_general_link(&self, name: &str) -> Option<Link> {
        let general = self.general?;

        general
            .definitions()
            .contains_key(name)
            .then(|| Link::Member {
                owner: general.type_name().to_owned(),
                name: name.to_owned(),
            })
    }

    fn push(tokens: &mut Vec<Token>, text: &str, highlight: Highlight, link: Option<Link>) {
        if text.is_empty() {
            return;
        }

        if highlight == Highlight::Plain
            && let Some(last) = tokens.last_mut()
            && last.highlight == Highlight::Plain
        {
            last.text.push_str(text);

            return;
        }

        tokens.push(Token {
            text: text.to_owned(),
            highlight,
            link,
        });
    }
}
