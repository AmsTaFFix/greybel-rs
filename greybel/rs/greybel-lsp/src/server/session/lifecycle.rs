use gen_lsp_types as lsp;
use greybel_documents::Uri;

use super::ClientSupport;
use crate::error::{ResponseError, Result};
use crate::from_lsp::TryFromLsp;
use crate::message::{Message, Response};
use crate::server::{Server, State};
use crate::settings::InitializationOptions;

impl Server {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "Request handlers share the dispatch table's signature"
    )]
    pub(in crate::server) fn initialize(
        &mut self,
        params: lsp::InitializeParams,
    ) -> Result<lsp::InitializeResult> {
        let options = InitializationOptions::read(params.initialization_options.as_ref()).map_err(
            |error| {
                ResponseError::create_invalid_params(format!(
                    "Invalid initialization options: {error}"
                ))
            },
        )?;

        self.dialect = options.to_dialect();
        self.workspace
            .set_options(self.settings.create_document_options(self.dialect));
        self.client = ClientSupport::from_capabilities(&params.capabilities);
        self.folders = Self::find_workspace_folders(&params);
        self.access
            .set_resolution(self.settings.create_resolution(&self.folders));
        self.state = State::Active;

        Ok(lsp::InitializeResult {
            capabilities: Self::create_capabilities(),
            server_info: Some(lsp::ServerInfo {
                name: Self::NAME.to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
        })
    }

    /// Requests wait until the files are read: an answer from a part of them would look complete.
    pub(in crate::server) fn discover_workspace(&mut self) {
        self.requests_before_files.get_or_insert_default();

        if self.client.configuration {
            self.request_configuration();
        } else {
            self.find_files();
        }
    }

    pub(in crate::server) fn shutdown(&mut self) {
        self.state = State::Teardown;

        let waiting_requests = self
            .requests_before_files
            .take()
            .into_iter()
            .flatten()
            .map(|request| request.id)
            .chain(self.fetch_handle.take_requests());

        for id in waiting_requests {
            self.outbound.push(Message::Response(Response::from_error(
                Some(id),
                ResponseError::create_closed(),
            )));
        }
    }

    pub(in crate::server) fn exit(&mut self) {
        self.state = State::Exit(i32::from(self.state != State::Teardown));
    }

    fn find_workspace_folders(params: &lsp::InitializeParams) -> Vec<Uri> {
        let folders = match &params.workspace_folders_initialize_params.workspace_folders {
            Some(lsp::WorkspaceFolders::WorkspaceFolderList(folders)) => {
                folders.iter().map(|folder| folder.uri.clone()).collect()
            }
            #[allow(deprecated)]
            _ => params.root_uri.iter().cloned().collect::<Vec<_>>(),
        };

        folders.iter().filter_map(Uri::try_from_lsp).collect()
    }
}
