use gen_lsp_types as lsp;
use greybel_core::Position;
use greybel_documents::Uri;
use greybel_library::Library;
use greybel_type_analyzer::{FileRenames, Location, MoveRefusal, WorkspaceEdit};

use super::{AnalyzedDocument, Server};
use crate::client_requests::MoveMemberRequest;
use crate::error::{ResponseError, Result};
use crate::from_lsp::FromLsp;
use crate::to_lsp::{
    AnnotatedWorkspaceEdit, DefinitionLink, DocumentHighlight, IncomingCall, OutgoingCall, ToLsp,
};

impl Server {
    pub(in crate::server) fn definition(
        &mut self,
        params: lsp::DefinitionParams,
    ) -> Result<Option<lsp::DefinitionResponse>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };
        let definitions = document.analyzer.definition(&document.uri, position);

        if definitions.is_empty() {
            return Ok(None);
        }

        let origin = self
            .client
            .definition_links
            .then(|| document.analyzer.definition_origin(&document.uri, position))
            .flatten();
        let Some(origin) = origin else {
            let locations = definitions.iter().map(ToLsp::to_lsp).collect();

            return Ok(Some(lsp::DefinitionResponse::Definition(
                lsp::Definition::LocationList(locations),
            )));
        };
        let links = definitions
            .iter()
            .map(|target| DefinitionLink { origin, target }.to_lsp())
            .collect();

        Ok(Some(lsp::DefinitionResponse::DefinitionLinkList(links)))
    }

    pub(in crate::server) fn type_definition(
        &mut self,
        params: lsp::TypeDefinitionParams,
    ) -> Result<Option<lsp::TypeDefinitionResponse>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };
        let locations: Vec<lsp::Location> = document
            .analyzer
            .type_definition(&document.uri, position)
            .iter()
            .map(ToLsp::to_lsp)
            .collect();

        Ok(
            (!locations.is_empty()).then_some(lsp::TypeDefinitionResponse::Definition(
                lsp::Definition::LocationList(locations),
            )),
        )
    }

    pub(in crate::server) fn implementation(
        &mut self,
        params: lsp::ImplementationParams,
    ) -> Result<Option<lsp::ImplementationResponse>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };
        let locations: Vec<lsp::Location> = document
            .analyzer
            .implementations(&document.uri, position)
            .iter()
            .map(ToLsp::to_lsp)
            .collect();

        Ok(
            (!locations.is_empty()).then_some(lsp::ImplementationResponse::Definition(
                lsp::Definition::LocationList(locations),
            )),
        )
    }

    pub(in crate::server) fn references(
        &mut self,
        params: lsp::ReferenceParams,
    ) -> Result<Option<Vec<lsp::Location>>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };

        let mut locations = document.analyzer.references(&document.uri, position);

        if !self.client.possible_references {
            locations.extend(self.possible_references_in_project(&document, position));
        }

        Ok(Some(locations.iter().map(ToLsp::to_lsp).collect()))
    }

    pub(in crate::server) fn possible_references(
        &mut self,
        params: lsp::TextDocumentPositionParams,
    ) -> Result<Vec<lsp::Location>> {
        let Some((document, position)) = AnalyzedDocument::resolve_with_search(self, &params)?
        else {
            return Ok(Vec::new());
        };

        Ok(self
            .possible_references_in_project(&document, position)
            .iter()
            .map(ToLsp::to_lsp)
            .collect())
    }

    fn possible_references_in_project(
        &self,
        document: &AnalyzedDocument<'_>,
        position: Position,
    ) -> Vec<Location> {
        let folder_of = |uri: &Uri| self.projects.select(uri).map(|project| &project.folder);
        let folder = folder_of(&document.uri);

        document
            .analyzer
            .possible_uses(&document.uri, position)
            .into_iter()
            .filter(|location| folder_of(&location.uri) == folder)
            .collect()
    }

    pub(in crate::server) fn document_highlight(
        &mut self,
        params: lsp::DocumentHighlightParams,
    ) -> Result<Option<Vec<lsp::DocumentHighlight>>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };

        Ok(Some(
            document
                .analyzer
                .references(&document.uri, position)
                .iter()
                .filter(|location| location.uri == document.uri)
                .map(|location| DocumentHighlight(location.range).to_lsp())
                .collect(),
        ))
    }

    pub(in crate::server) fn prepare_rename(
        &mut self,
        params: lsp::PrepareRenameParams,
    ) -> Result<Option<lsp::PrepareRenameResult>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };

        Ok(document
            .analyzer
            .prepare_rename(&document.uri, position)
            .map(|range| lsp::PrepareRenameResult::Range(range.to_lsp())))
    }

    pub(in crate::server) fn rename(
        &mut self,
        params: lsp::RenameParams,
    ) -> Result<Option<lsp::WorkspaceEdit>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };

        if document
            .analyzer
            .prepare_rename(&document.uri, position)
            .is_none()
        {
            return Ok(None);
        }

        let Some(mut edit) = document
            .analyzer
            .rename(&document.uri, position, &params.new_name)
        else {
            return Err(ResponseError::create_request_failure(format!(
                "\"{}\" is not a valid name.",
                params.new_name
            )));
        };

        self.check_edited_files(&mut edit, &document.uri, "rename")?;

        if let Some(builtin) = edit.builtin_uses.first() {
            return Err(ResponseError::create_request_failure(format!(
                "Can't rename: `{}` at {}:{} also calls the {} {} `{}`.",
                builtin.text,
                builtin.location.uri.label(),
                builtin.location.range.start.line,
                builtin.type_names.join(" and "),
                if builtin.type_names.len() > 1 {
                    "methods"
                } else {
                    "method"
                },
                builtin.name
            )));
        }

        if let Some(conflict) = &edit.name_conflict {
            return Err(ResponseError::create_request_failure(
                conflict.describe(&params.new_name),
            ));
        }

        if edit.possible_changes.is_empty() && edit.passed_name_changes.is_empty() {
            return Ok(Some(edit.to_lsp()));
        }

        if self.client.change_annotations {
            return Ok(Some(AnnotatedWorkspaceEdit(&edit).to_lsp()));
        }

        for (changes, text) in [
            (
                &edit.possible_changes,
                "possible uses, whose receiver type is unknown",
            ),
            (
                &edit.passed_name_changes,
                "names passed with their map to a function that uses them as a key",
            ),
        ] {
            let places: Vec<String> = changes
                .iter()
                .flat_map(|(source, edits)| {
                    edits.iter().map(move |change| {
                        format!("{}:{}", source.label(), change.range.start.line)
                    })
                })
                .collect();

            if places.is_empty() {
                continue;
            }

            self.outbound
                .notify::<lsp::ShowMessageNotification>(lsp::ShowMessageParams {
                    kind: lsp::MessageType::Warning,
                    message: format!(
                        "Not renamed: {} {text}, at {}. Check them and rename them by hand.",
                        places.len(),
                        places.join(", ")
                    ),
                });
        }

        Ok(Some(edit.to_lsp()))
    }

    /// Refuses an edit of a library module, or of a file outside the project of `uri`.
    fn check_edited_files(&self, edit: &mut WorkspaceEdit, uri: &Uri, action: &str) -> Result<()> {
        let library = edit.extract_files(Library::is_module);

        if let Some((source, edits)) = library.changes.iter().next() {
            let line = edits.first().map_or(0, |change| change.range.start.line);

            return Err(ResponseError::create_request_failure(format!(
                "Can't {action}: {}:{line} uses it, and library modules can't be edited.",
                source.label()
            )));
        }

        let project = self.projects.select(uri).map(|project| &project.folder);
        let outside_project = edit.extract_files(|uri| {
            self.projects.select(uri).map(|project| &project.folder) != project
        });

        if let Some((source, edits)) = outside_project.changes.iter().next() {
            let line = edits.first().map_or(0, |change| change.range.start.line);

            return Err(ResponseError::create_request_failure(format!(
                "Can't {action}: {}:{line} uses it, and it belongs to another project.",
                source.label()
            )));
        }

        Ok(())
    }

    pub(in crate::server) fn move_member(
        &mut self,
        params: MoveMemberRequest,
    ) -> Result<lsp::WorkspaceEdit> {
        let position_params = &params.text_document_position_params;
        let uri = Self::parse_uri(&position_params.text_document.uri)?;
        let position = Position::from_lsp(position_params.position);
        let target = Self::parse_uri(&params.target_uri)?;
        let refuse =
            |refusal: MoveRefusal| ResponseError::create_request_failure(refusal.to_string());

        self.analyzer()
            .check_member_move(&uri, position, &target)
            .map_err(refuse)?;

        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, position_params)?
        else {
            return Err(ResponseError::create_invalid_params(format!(
                "{} is not loaded",
                position_params.text_document.uri.0
            )));
        };
        let mut edit = document
            .analyzer
            .move_member(&document.uri, position, &target)
            .map_err(refuse)?;

        self.check_edited_files(&mut edit, &document.uri, "move")?;

        Ok(edit.to_lsp())
    }

    /// The renames of `params` that the server can read.
    pub(in crate::server) fn parse_file_renames(
        params: &lsp::RenameFilesParams,
    ) -> Result<Vec<(Uri, Uri)>> {
        params
            .files
            .iter()
            .map(|file| {
                Ok((
                    Self::parse_uri(&file.old_uri)?,
                    Self::parse_uri(&file.new_uri)?,
                ))
            })
            .collect()
    }

    pub(in crate::server) fn will_rename_files(
        &mut self,
        params: lsp::RenameFilesParams,
    ) -> Result<Option<lsp::WorkspaceEdit>> {
        let renames = Self::parse_file_renames(&params)?;
        let mut edit = self.analyzer().rename_files(FileRenames(&renames));

        let _ = edit.extract_files(Library::is_module);

        Ok((!edit.changes.is_empty()).then(|| edit.to_lsp()))
    }

    pub(in crate::server) fn prepare_call_hierarchy(
        &mut self,
        params: lsp::CallHierarchyPrepareParams,
    ) -> Result<Option<Vec<lsp::CallHierarchyItem>>> {
        let params = params.text_document_position_params;
        let Some(document) = AnalyzedDocument::resolve(self, &params.text_document.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(params.position);
        let items: Vec<lsp::CallHierarchyItem> = document
            .analyzer
            .prepare_call_hierarchy(&document.uri, position)
            .iter()
            .map(ToLsp::to_lsp)
            .collect();

        Ok((!items.is_empty()).then_some(items))
    }

    /// The code outside functions appears as a caller with its file's item, whose position names no function.
    fn is_file_item(item: &lsp::CallHierarchyItem) -> bool {
        item.kind == lsp::SymbolKind::File
    }

    pub(in crate::server) fn incoming_calls(
        &mut self,
        params: lsp::CallHierarchyIncomingCallsParams,
    ) -> Result<Option<Vec<lsp::CallHierarchyIncomingCall>>> {
        let item = params.item;

        if Self::is_file_item(&item) {
            return Ok(Some(Vec::new()));
        }

        let position_params = lsp::TextDocumentPositionParams::new(
            lsp::TextDocumentIdentifier::new(item.uri),
            item.selection_range.start,
        );
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_search(self, &position_params)?
        else {
            return Ok(None);
        };

        Ok(Some(
            document
                .analyzer
                .incoming_calls(&document.uri, position)
                .iter()
                .map(|call| IncomingCall(call).to_lsp())
                .collect(),
        ))
    }

    pub(in crate::server) fn outgoing_calls(
        &mut self,
        params: lsp::CallHierarchyOutgoingCallsParams,
    ) -> Result<Option<Vec<lsp::CallHierarchyOutgoingCall>>> {
        let item = params.item;

        if Self::is_file_item(&item) {
            return Ok(Some(Vec::new()));
        }

        let Some(document) = AnalyzedDocument::resolve(self, &item.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(item.selection_range.start);

        Ok(Some(
            document
                .analyzer
                .outgoing_calls(&document.uri, position)
                .iter()
                .map(|call| OutgoingCall(call).to_lsp())
                .collect(),
        ))
    }
}
