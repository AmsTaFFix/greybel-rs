//! What the edits of whole modules share: files that declare one map, fill it and export it.

mod circles;
mod file_changes;
mod member;
mod module_file;
mod refusal;

pub(super) use file_changes::{FileChanges, InsertionPlace, LineRange, NewImport};
pub(super) use member::{ModuleMember, Uses};
pub(super) use module_file::{
    Binding, ImportingFile, ModuleFile, contains, defined_names, is_variable,
};
pub use refusal::EditRefusal;

pub(super) type Result<T> = std::result::Result<T, EditRefusal>;
