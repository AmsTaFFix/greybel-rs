mod kind;
mod roles;
mod scanner;

pub use self::kind::HighlightKind;
use self::roles::IdentifierRoleTable;
use self::scanner::TokenScanner;
use crate::{Ast, Dialect, Lexer, Span, TokenStream};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightToken {
    pub span: Span,
    pub kind: HighlightKind,
    pub library: bool,
}

pub struct Highlighter<'a> {
    ast: &'a Ast,
    roles: IdentifierRoleTable<'a>,
    library: Option<&'a dyn Fn(&str) -> bool>,
}

impl<'a> Highlighter<'a> {
    #[must_use]
    pub fn new(ast: &'a Ast) -> Self {
        Self {
            ast,
            roles: IdentifierRoleTable::from_ast(ast),
            library: None,
        }
    }

    #[must_use]
    pub fn with_library(self, is_library: &'a dyn Fn(&str) -> bool) -> Self {
        Self {
            library: Some(is_library),
            ..self
        }
    }

    #[must_use]
    pub fn tokens(&self, dialect: Dialect) -> Vec<HighlightToken> {
        let lexer = Lexer::new(self.ast.source(), dialect, dialect.default_version());
        let mut scanner = TokenScanner::new(&self.roles, self.library);
        let mut stream = TokenStream::new_unsafe();

        scanner.scan(&lexer, &mut stream);

        scanner.into_tokens()
    }
}
