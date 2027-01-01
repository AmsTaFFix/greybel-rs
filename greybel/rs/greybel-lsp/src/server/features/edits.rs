use gen_lsp_types as lsp;
use greybel_core::{ColumnSettings, Range};
use greybel_transpiler::{BuildMode, TranspileOptions, Transpiler};

use super::Server;
use crate::error::Result;
use crate::from_lsp::FromLsp;
use crate::to_lsp::ToLsp;

impl Server {
    pub(in crate::server) fn code_action(
        &mut self,
        params: lsp::CodeActionParams,
    ) -> Result<Option<Vec<lsp::CodeActionResponse>>> {
        let uri = Self::parse_uri(&params.text_document.uri)?;

        if self.workspace.file(&uri).is_none() {
            return Ok(None);
        }

        let range = Range::from_lsp(params.range);
        let mut diagnostics = self.diagnostics_to_fix(&uri)?;

        diagnostics.retain(|diagnostic| diagnostic.touches(range));

        if diagnostics.is_empty() {
            return Ok(Some(Vec::new()));
        }

        self.analyze_programs(&self.analyzer().type_program_uris(&uri))?;

        Ok(Some(
            self.analyzer()
                .code_actions_for(&uri, &diagnostics)
                .iter()
                .map(|action| lsp::CodeActionResponse::CodeAction(action.to_lsp()))
                .collect(),
        ))
    }

    pub(in crate::server) fn format_document(
        &mut self,
        params: lsp::DocumentFormattingParams,
    ) -> Result<Option<Vec<lsp::TextEdit>>> {
        let uri = Self::parse_uri(&params.text_document.uri)?;

        if !self.settings.features.formatting {
            return Ok(None);
        }

        let Some(file) = self.workspace.file(&uri) else {
            return Ok(None);
        };
        let settings = self.settings_for(&uri);
        let parse = file.parse_with_comments(self.workspace.db());
        let (Some(ast), []) = (parse.ast(), parse.errors()) else {
            return Ok(None);
        };
        let options = TranspileOptions {
            dialect: self.dialect,
            mode: BuildMode::Beautify(settings.beautify_options()),
            dev_mode: true,
            strict_mode: settings.source.strict_mode,
            retain_multiline_strings: true,
            ..TranspileOptions::default()
        };
        let Ok(mut beautified_text) = Transpiler::new(&options).emit(ast) else {
            return Ok(None);
        };

        if ast.source().ends_with('\n') && !beautified_text.ends_with('\n') {
            beautified_text.push('\n');
        }

        if beautified_text == ast.source() {
            return Ok(Some(Vec::new()));
        }

        Ok(Some(vec![lsp::TextEdit {
            range: lsp::Range {
                start: lsp::Position::default(),
                end: ast
                    .lines()
                    .position(
                        u32::try_from(ast.source().len()).unwrap_or(u32::MAX),
                        ColumnSettings::default(),
                    )
                    .to_lsp(),
            },
            new_text: beautified_text,
        }]))
    }
}
