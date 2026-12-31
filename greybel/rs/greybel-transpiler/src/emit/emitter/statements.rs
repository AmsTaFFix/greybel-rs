use greybel_core::NodeId;
use greybel_core::syntax::Return;
use greybel_symbols::Keyword;

use super::Emitter;
use crate::emit::{EmitFlags, EmitState};
use crate::error::Result;

pub(crate) trait EmitStatements: Emitter {
    fn emit_keyword(&mut self, state: &mut EmitState<'_>, keyword: Keyword) -> Result<()> {
        state.push_keyword(keyword);

        Ok(())
    }

    fn emit_return(&mut self, state: &mut EmitState<'_>, node: &Return) -> Result<()> {
        state.push_keyword(Keyword::Return);

        match node.argument {
            Some(argument) => {
                state.push(" ");

                self.emit(state, argument, EmitFlags::default())
            }
            None => Ok(()),
        }
    }

    fn emit_first(&mut self, state: &mut EmitState<'_>, body: &[NodeId]) -> Result<()> {
        match body.first() {
            Some(&item) => self.emit(state, item, EmitFlags::default()),
            None => Ok(()),
        }
    }

    fn emit_statements(&mut self, state: &mut EmitState<'_>, statements: &[NodeId]) -> Result<()> {
        for (index, &statement) in statements.iter().enumerate() {
            if index > 0 {
                self.separate_statements(state);
            }

            self.emit(state, statement, EmitFlags::default())?;
        }

        Ok(())
    }
}

impl<E: Emitter> EmitStatements for E {}
