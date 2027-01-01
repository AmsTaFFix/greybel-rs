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
mod type_hierarchy;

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

    /// Analyzes the programs that a search for the name at the position reads.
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

        server.analyze_programs(&programs)?;

        Ok(Some((document, position)))
    }

    /// Analyzes `type_program_uris`: the programs that `hover`, `completion`, `completionItem/resolve`
    /// and `signatureHelp` read for types.
    fn resolve_with_type_analysis(server: &'a Server, uri: &lsp::Uri) -> Result<Option<Self>> {
        let Some(document) = Self::resolve(server, uri)? else {
            return Ok(None);
        };

        server.analyze_types(&document.uri)?;

        Ok(Some(document))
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
    /// Starts no further analysis once the client cancels the request.
    pub(in crate::server) fn analyze_programs(&self, programs: &[Uri]) -> Result<()> {
        let (input, request) = (&self.input, &self.current_request);

        self.analyzer().analyze_programs(programs, || {
            request
                .as_ref()
                .is_some_and(|id| input.has_cancellation(id))
        });

        self.check_cancellation()
    }

    /// Analyzes the `type_program_uris` of a file.
    pub(in crate::server) fn analyze_types(&self, uri: &Uri) -> Result<()> {
        let (input, request) = (&self.input, &self.current_request);
        let analyzer = self.analyzer();

        analyzer.analyze_types(&analyzer.type_program_uris(uri), || {
            request
                .as_ref()
                .is_some_and(|id| input.has_cancellation(id))
        });

        self.check_cancellation()
    }

    fn parse_uri(uri: &lsp::Uri) -> Result<Uri> {
        Uri::try_from_lsp(uri)
            .ok_or_else(|| ResponseError::create_invalid_params(format!("Invalid URI: {}", uri.0)))
    }
}
