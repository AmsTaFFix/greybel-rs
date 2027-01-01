mod client_files;
mod dependencies;
mod diagnostics;
mod document_table;
mod file_watcher;
mod folder_search;
mod import_search;
#[cfg(not(target_family = "wasm"))]
mod local_files;
mod projects;
mod residency;
mod sidx;
mod sync;
mod workspace;

pub(in crate::server) use client_files::ClientFileTable;
pub(in crate::server) use document_table::DocumentTable;
pub(in crate::server) use file_watcher::FileWatcher;
pub(in crate::server) use folder_search::FolderSearchQueue;
