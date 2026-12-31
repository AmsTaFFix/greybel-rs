use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use duplex_protocol::Definition;
use typedef_schema::{MinorVersionTable, VersionHistory};

use super::output_folder::OutputFolder;

#[must_use]
pub fn load_major(name: &str, major: u16) -> MinorVersionTable<'static, Definition> {
    thread_local! {
        static HISTORY_CACHE: RefCell<HashMap<PathBuf, &'static VersionHistory<Definition>>> = RefCell::default();
    }

    let folder = Path::new(env!("PROTOCOLS")).join(name);
    let history = HISTORY_CACHE.with(|histories| {
        *histories
            .borrow_mut()
            .entry(folder.clone())
            .or_insert_with(|| {
                let history = VersionHistory::<Definition>::load(&folder).unwrap_or_else(|error| {
                    panic!("{}: the versions load: {error}", folder.display())
                });

                Box::leak(Box::new(history))
            })
    });

    history
        .find_major(major)
        .unwrap_or_else(|| panic!("{}: major {major} is defined", folder.display()))
}

#[must_use]
pub fn create_typescript(package: &'static str) -> OutputFolder {
    OutputFolder::create_typescript(Path::new(env!("GREYBEL_TS")).join(package), package)
}

#[must_use]
pub fn create_csharp(folder: &str, package: &'static str) -> OutputFolder {
    OutputFolder::create_csharp(Path::new(env!("GREYBEL_DOTNET")).join(folder), package)
}
