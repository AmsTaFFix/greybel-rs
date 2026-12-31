mod env_condition;
mod envar;
mod file;
mod import;
mod include;
mod inject;
mod line;

pub use env_condition::{ElseEnvRule, EndIfEnvRule, EnvCondition, IfEnvRule};
pub use envar::{Envar, EnvarExpressionRule, EnvarStatementRule};
pub use file::{File, FileRule};
pub use import::{Import, ImportRule};
pub use include::{Include, IncludeRule};
pub use inject::{Inject, InjectExpressionRule, InjectStatementRule};
pub use line::{Line, LineRule};

use crate::ast::TextSpan;
use crate::parser::Expectation;
use crate::position::Span;
use crate::{NodeId, ParseResult, Parser};

impl Parser<'_> {
    fn parse_directive_path(&mut self) -> ParseResult<TextSpan> {
        if let Some(string) = self.token().as_string() {
            let path = string.text();

            self.advance()?;

            return Ok(path);
        }

        let start = self.token().span().start;
        let mut end = start;

        while !(self.token().is_eol() || self.token().is_comment() || self.token().is_eof()) {
            end = self.token().span().end;
            self.advance()?;
        }

        self.advance()?;

        Ok(TextSpan::new(Span::new(start, end)))
    }

    fn emit_directive(&mut self, item: NodeId) -> ParseResult<()> {
        let depth = self.stream.blocks().depth();

        self.emit_statement(depth, item, true);
        self.consume(Expectation::Eol)?;

        Ok(())
    }
}
