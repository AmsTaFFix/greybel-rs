mod client_requests;
mod error;
mod from_lsp;
mod input_monitor;
mod message;
mod semantic_tokens;
mod server;
mod settings;
mod to_lsp;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use greybel_project as greybel;

    pub mod language_server;
}

pub use client_requests::{
    FileRead, FileSearch, FindFilesRequest, FindFolderFilesRequest, FolderSearch, ImportSearch,
    ImportSearchRequest, LibraryModuleRead, LibraryModuleRequest, MemberMove, MoveMemberRequest,
    PossibleReferences, ReadFileRequest,
};
pub use error::{ResponseError, Result};
pub use gen_lsp_types as types;
pub use greybel_documents::Uri;
pub use input_monitor::InputMonitor;
pub use message::{Message, Notification, Request, RequestId, Response};
pub use server::Server;
pub use settings::{
    Dialect, FeatureSwitches, InitializationOptions, InlayHintSwitches, LanguageServerSettings,
};
