#![expect(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    clippy::unused_self,
    reason = "Request handlers share the dispatch table's signature"
)]

mod assist;
mod edits;
mod highlight;
mod navigation;
mod ranges;
mod symbols;

use gen_lsp_types as lsp;
use greybel_core::Position;
use greybel_documents::Uri;
use greybel_type_analyzer::Analyzer;

use super::Server;
use crate::error::{ResponseError, Result};
use crate::from_lsp::{FromLsp, TryFromLsp};
use crate::to_lsp::Markup;

struct AnalyzedDocument<'a> {
    uri: Uri,
    analyzer: Analyzer<'a>,
    markup: Markup,
}

impl<'a> AnalyzedDocument<'a> {
    fn resolve(server: &'a Server, uri: &lsp::Uri) -> Result<Option<Self>> {
        let uri = Server::parse_uri(uri)?;

        if server.workspace.file(&uri).is_none() {
            return Ok(None);
        }

        Ok(Some(Self {
            uri,
            analyzer: server.analyzer(),
            markup: Markup {
                markdown: server.client.markdown,
                language: server.dialect.name(),
            },
        }))
    }

    /// Checks for cancellation between program analyses.
    fn resolve_with_analysis(server: &'a Server, uri: &lsp::Uri) -> Result<Option<Self>> {
        let Some(document) = Self::resolve(server, uri)? else {
            return Ok(None);
        };

        for entry in document.analyzer.entry_uris(&document.uri) {
            server.check_cancellation()?;

            let _ = document.analyzer.analysis(&entry);
        }

        server.check_cancellation()?;

        Ok(Some(document))
    }

    /// Like `resolve_with_analysis`, but analyzes only the programs that a search for the name at the position reads.
    fn resolve_with_search(
        server: &'a Server,
        params: &lsp::TextDocumentPositionParams,
    ) -> Result<Option<(Self, Position)>> {
        let Some(document) = Self::resolve(server, &params.text_document.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(params.position);

        let programs = document
            .analyzer
            .search_program_uris(&document.uri, position);

        for programs in programs.chunks(Analyzer::program_parallelism()) {
            server.check_cancellation()?;

            document.analyzer.analyze_programs(programs);
        }

        server.check_cancellation()?;

        Ok(Some((document, position)))
    }

    /// Like `resolve_with_analysis`, but analyzes only `type_program_uris`: the programs that `hover`,
    /// `completion`, `completionItem/resolve`, `signatureHelp` and `outgoing_calls` read for types.
    fn resolve_with_type_analysis(server: &'a Server, uri: &lsp::Uri) -> Result<Option<Self>> {
        let Some(document) = Self::resolve(server, uri)? else {
            return Ok(None);
        };

        for program in document.analyzer.type_program_uris(&document.uri) {
            server.check_cancellation()?;

            let _ = document.analyzer.analysis(&program);
        }

        server.check_cancellation()?;

        Ok(Some(document))
    }

    fn resolve_with_position(
        server: &'a Server,
        params: &lsp::TextDocumentPositionParams,
    ) -> Result<Option<(Self, Position)>> {
        let document = Self::resolve_with_analysis(server, &params.text_document.uri)?;

        Ok(document.map(|document| (document, Position::from_lsp(params.position))))
    }

    /// Like `resolve_with_type_analysis`, but with the request's position.
    fn resolve_with_type_position(
        server: &'a Server,
        params: &lsp::TextDocumentPositionParams,
    ) -> Result<Option<(Self, Position)>> {
        let document = Self::resolve_with_type_analysis(server, &params.text_document.uri)?;

        Ok(document.map(|document| (document, Position::from_lsp(params.position))))
    }
}

impl Server {
    fn parse_uri(uri: &lsp::Uri) -> Result<Uri> {
        Uri::try_from_lsp(uri)
            .ok_or_else(|| ResponseError::create_invalid_params(format!("Invalid URI: {}", uri.0)))
    }
}
