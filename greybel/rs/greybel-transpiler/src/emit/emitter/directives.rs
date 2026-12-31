use greybel_core::NodeId;
use greybel_core::syntax::greybel::{Envar, File, Import};
use greybel_core::syntax::greyscript::ImportCode;
use greybel_documents::ModuleId;
use greybel_symbols::contextual_keywords::FROM;
use greybel_symbols::delimiters::{ESCAPED_QUOTE, QUOTE, STATEMENT_SEPARATOR};
use greybel_symbols::literals::NULL;
use greybel_symbols::{Keyword, Punct};

use super::{EmitStatements, Emitter};
use crate::emit::{EmitFlags, EmitState};
use crate::error::Result;

pub(crate) trait DirectiveEmitter: Emitter {
    fn emit_import_code(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &ImportCode,
    ) -> Result<()> {
        if state.options().dev_mode {
            state.push_import_code_source(node, !Self::RETAINS_COMMENTS);

            return Ok(());
        }

        if !node.emission {
            return Ok(());
        }

        if !node.evaluation || state.graph().is_none() {
            let text = state.read(node.directory);

            self.push_import_code(state, &text);

            return Ok(());
        }

        let files = state.take_once_files(id);

        self.emit_once_files(state, &files)
    }

    fn push_import_code(&mut self, state: &mut EmitState<'_>, path: &str) {
        state.push_keyword(Keyword::ImportCode);
        state.push_punct(Punct::LParen);
        state.write_quoted_text(path);
        state.push_punct(Punct::RParen);
    }

    fn emit_once_files(&mut self, state: &mut EmitState<'_>, files: &[ModuleId]) -> Result<()> {
        let Some(graph) = state.graph() else {
            return Ok(());
        };

        let plan = graph.once_plan();

        for (index, &file) in files.iter().enumerate() {
            if index > 0 && !plan.is_inline(files[index - 1]) {
                state.push_eol();
            }

            if plan.is_inline(file) {
                state.with_module(file, |state| {
                    let root = state.ast().root();

                    self.emit(state, root, EmitFlags::default())
                })?;
            } else {
                let path = state.output_path(file);

                self.push_import_code(state, &path);
            }
        }

        Ok(())
    }

    fn emit_envar(&mut self, state: &mut EmitState<'_>, node: &Envar) -> Result<()> {
        if state.options().dev_mode {
            {
                let text = state.read(node.name);

                state.push_keyword(Keyword::Envar);
                state.push(" ");
                state.push(&text);
            };

            return Ok(());
        }

        match state
            .options()
            .environment
            .get(state.read(node.name).as_ref())
        {
            Some(value) if !value.is_empty() => {
                state.write_quoted_text(&value.replace(QUOTE, ESCAPED_QUOTE));
            }
            _ => state.push(NULL),
        }

        Ok(())
    }

    fn emit_import(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Import) -> Result<()> {
        let Some(dependency) = state.dependency_module(id) else {
            let has_comment_prefix = Self::RETAINS_COMMENTS && node.has_comment_prefix;

            state.push_keyword(if has_comment_prefix {
                node.keyword()
            } else {
                Keyword::Import
            });
            state.push(" ");

            match node.target {
                Some(target) => {
                    let target_text = state.ast().slice(target).to_owned();

                    state.push(&target_text);
                }
                None => self.emit(state, node.name, EmitFlags::default())?,
            }

            {
                let text = state.read(node.path);

                state.push(" ");
                state.push(FROM);
                state.push(" ");
                state.write_quoted_text(&text);
                if !has_comment_prefix {
                    state.push(STATEMENT_SEPARATOR);
                }
            };

            return Ok(());
        };

        self.emit(state, node.name, EmitFlags::default())?;

        let call = self.require_assignment(state, state.namespace(dependency));

        state.push(&call);

        let bindings = state.ast().list(node.bindings).to_vec();

        if bindings.is_empty() {
            return Ok(());
        }

        state.push_eol();

        self.emit_statements(state, &bindings)
    }

    fn emit_file(&mut self, state: &mut EmitState<'_>, node: &File) -> Result<()> {
        if state.options().dev_mode {
            state.push_keyword(Keyword::Filename);

            return Ok(());
        }

        let name = node.filename.rsplit(['/', '\\']).next().unwrap_or_default();

        state.write_quoted_text(name);

        Ok(())
    }
}

impl<E: Emitter> DirectiveEmitter for E {}
