use std::rc::Rc;

use greyhack_world_modules::Dep;

use crate::WorldRef;
use crate::storage::ComputerRepository;
use crate::systems::{
    FileChangeService, FileLookup, FilePermissionService, FileSizeService, LogService, UserService,
};

pub mod content;
pub mod create;
pub mod failure;
pub mod transfer;

pub struct ScriptFileService {
    pub(crate) world: WorldRef,
    pub(crate) users: Dep<UserService>,
    pub(crate) changes: Dep<FileChangeService>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) permissions: Dep<FilePermissionService>,
    pub(crate) sizes: Dep<FileSizeService>,
    pub(crate) logs: Dep<LogService>,
    pub traces: Dep<dyn crate::PlayerTraceService>,
    pub(crate) computer_rows: Rc<ComputerRepository>,
}

impl ScriptFileService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            traces: registry.request(),
            users: registry.request(),
            changes: registry.request(),
            lookup: registry.request(),
            permissions: registry.request(),
            sizes: registry.request(),
            logs: registry.request(),
            computer_rows,
        }
    }
}
