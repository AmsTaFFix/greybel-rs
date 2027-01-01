use gen_lsp_types::{self as lsp, ErrorCodes, LspRequestMethod, Request as LspRequest};

use crate::client_requests::{ImportSearch, LibraryModuleRead, MemberMove, PossibleReferences};
use crate::error::{ResponseError, Result};
use crate::message::{Request, Response};
use crate::server::{Server, State};

struct Route {
    method: LspRequestMethod<'static>,
    handle: fn(&mut Server, Request) -> Response,
}

macro_rules! route {
    ($request:ty => $handler:ident) => {
        Route {
            method: <$request>::METHOD,
            handle: |server, request| server.respond::<$request>(request, Server::$handler),
        }
    };
}

impl Server {
    const REQUESTS: &[Route] = &[
        route!(lsp::InitializeRequest => initialize),
        Route {
            method: lsp::ShutdownRequest::METHOD,
            handle: |server, request| {
                server.respond::<lsp::ShutdownRequest>(request, |server, ()| {
                    server.shutdown();

                    Ok(())
                })
            },
        },
        route!(lsp::HoverRequest => hover),
        route!(lsp::CompletionRequest => completion),
        route!(lsp::CompletionResolveRequest => completion_resolve),
        route!(lsp::SignatureHelpRequest => signature_help),
        route!(lsp::DefinitionRequest => definition),
        route!(lsp::TypeDefinitionRequest => type_definition),
        route!(lsp::ImplementationRequest => implementation),
        route!(lsp::TypeHierarchyPrepareRequest => prepare_type_hierarchy),
        route!(lsp::TypeHierarchySupertypesRequest => type_hierarchy_supertypes),
        route!(lsp::TypeHierarchySubtypesRequest => type_hierarchy_subtypes),
        route!(lsp::CallHierarchyPrepareRequest => prepare_call_hierarchy),
        route!(lsp::CallHierarchyIncomingCallsRequest => incoming_calls),
        route!(lsp::CallHierarchyOutgoingCallsRequest => outgoing_calls),
        route!(lsp::ReferencesRequest => references),
        route!(PossibleReferences => possible_references),
        route!(lsp::DocumentHighlightRequest => document_highlight),
        route!(lsp::PrepareRenameRequest => prepare_rename),
        route!(lsp::RenameRequest => rename),
        route!(lsp::WillRenameFilesRequest => will_rename_files),
        route!(MemberMove => move_member),
        route!(lsp::SemanticTokensRequest => semantic_tokens_full),
        route!(lsp::DocumentSymbolRequest => document_symbol),
        route!(lsp::WorkspaceSymbolRequest => workspace_symbol),
        route!(lsp::CodeActionRequest => code_action),
        route!(lsp::FoldingRangeRequest => folds),
        route!(lsp::InlayHintRequest => inlay_hints),
        route!(lsp::SelectionRangeRequest => selection_range),
        route!(lsp::DocumentColorRequest => document_colors),
        route!(lsp::ColorPresentationRequest => color_presentations),
        route!(lsp::DocumentFormattingRequest => format_document),
        Route {
            method: LibraryModuleRead::METHOD,
            handle: |server, request| {
                server.respond::<LibraryModuleRead>(request, |_, params| Ok(params.read_source()))
            },
        },
    ];

    pub(in crate::server) fn dispatch_request(&mut self, request: Request) -> Option<Response> {
        if let Some(refusal) = self.check_state(&request) {
            return Some(Response::from_error(Some(request.id), refusal));
        }

        if !request.is::<lsp::ShutdownRequest>()
            && let Some(requests) = &mut self.requests_before_files
        {
            requests.push(request);

            return None;
        }

        if request.method == ImportSearch::METHOD.as_str() {
            return self.handle_import_search(request);
        }

        let active_roots = self.prepare_request(&request);

        if !active_roots.is_empty() {
            self.fetch_handle
                .request_queue
                .push((request, active_roots));

            return None;
        }

        Some(
            match Self::REQUESTS
                .iter()
                .find(|route| route.method.as_str() == request.method)
            {
                Some(route) => (route.handle)(self, request),
                None => {
                    let message = format!("\"{}\" is not supported", request.method);

                    Response::from_error(
                        Some(request.id),
                        ResponseError::new(ErrorCodes::MethodNotFound, message),
                    )
                }
            },
        )
    }

    fn check_state(&self, request: &Request) -> Option<ResponseError> {
        let initialize = request.is::<lsp::InitializeRequest>();
        let (code, message) = match self.state {
            State::Initial if !initialize => (
                ErrorCodes::ServerNotInitialized,
                "the server is not initialized",
            ),
            State::Active if initialize => (
                ErrorCodes::InvalidRequest,
                "the server is already initialized",
            ),
            State::Teardown | State::Exit(_) => {
                (ErrorCodes::InvalidRequest, "the server is closed")
            }
            _ => return None,
        };

        Some(ResponseError::new(code, message))
    }

    fn respond<R: LspRequest>(
        &mut self,
        request: Request,
        handle: impl FnOnce(&mut Self, R::Params) -> Result<R::Result>,
    ) -> Response {
        let params = match request.params::<R>() {
            Ok(params) => params,
            Err(error) => {
                return Response::from_error(
                    Some(request.id),
                    ResponseError::create_invalid_params(error.to_string()),
                );
            }
        };

        match handle(self, params) {
            Ok(result) => Response::from_result::<R>(request.id, result),
            Err(error) => Response::from_error(Some(request.id), error),
        }
    }
}
