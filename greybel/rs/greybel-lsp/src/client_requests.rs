use gen_lsp_types::{
    Location, LspRequestMethod, MessageDirection, Request, TextDocumentPositionParams,
    Uri as LspUri, WorkspaceEdit,
};
use greybel_documents::Uri;
use greybel_library::Library;
use serde::{Deserialize, Serialize};

pub enum FileRead {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadFileRequest {
    pub uri: String,
}

impl Request for FileRead {
    type Params = ReadFileRequest;
    type Result = Option<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ServerToClient;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/read-file");
}

pub enum FileSearch {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindFilesRequest {
    pub include: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<String>,
}

impl Request for FileSearch {
    type Params = FindFilesRequest;
    type Result = Vec<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ServerToClient;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/find-files");
}

/// Server request for the files below each of `uris` that is a folder; files and missing paths are skipped.
/// `include` is relative to each folder and `exclude` to its workspace folder. When a client rejects this request,
/// the server sends `custom/find-files` instead.
pub enum FolderSearch {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindFolderFilesRequest {
    pub uris: Vec<String>,
    pub include: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<String>,
}

impl Request for FolderSearch {
    type Params = FindFolderFilesRequest;
    type Result = Vec<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ServerToClient;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/find-folder-files");
}

/// Client request for the files a document imports through `#include`, `#include_once`, `#include type`, `#import` and
/// `import_code`, directly or through other imported files, in the order they are imported. The document is not
/// listed; missing files are skipped.
pub enum ImportSearch {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSearchRequest {
    pub uri: String,
}

impl Request for ImportSearch {
    type Params = ImportSearchRequest;
    type Result = Vec<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ClientToServer;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/imported-files");
}

/// Client request for the uses of a member's name that `textDocument/references` can't be sure of: the receiver's type
/// is unknown, so each may be another map's member. A client that sets the experimental capability
/// `possibleReferences` gets them only here; for other clients `textDocument/references` also lists them.
pub enum PossibleReferences {}

impl Request for PossibleReferences {
    type Params = TextDocumentPositionParams;
    type Result = Vec<Location>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ClientToServer;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/possible-references");
}

/// Client request for the edit that moves a member `Name.member = value` of a module to the module in the file
/// `target_uri`. The server answers with an error that names the place in the way if it can't.
pub enum MemberMove {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveMemberRequest {
    #[serde(flatten)]
    pub text_document_position_params: TextDocumentPositionParams,
    pub target_uri: LspUri,
}

impl Request for MemberMove {
    type Params = MoveMemberRequest;
    type Result = WorkspaceEdit;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ClientToServer;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/move-member");
}

/// Client request for the source of a module Greybel ships, such as `greybel:util`, so an editor can show the file a
/// definition or reference points into; `null` for other URIs.
pub enum LibraryModuleRead {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryModuleRequest {
    pub uri: String,
}

impl LibraryModuleRequest {
    #[must_use]
    pub fn read_source(&self) -> Option<String> {
        Uri::parse(&self.uri)
            .ok()
            .and_then(|uri| Library::read(&uri))
            .map(str::to_owned)
    }
}

impl Request for LibraryModuleRead {
    type Params = LibraryModuleRequest;
    type Result = Option<String>;

    const MESSAGE_DIRECTION: MessageDirection = MessageDirection::ClientToServer;
    const METHOD: LspRequestMethod<'static> = LspRequestMethod::new("custom/library-module");
}
