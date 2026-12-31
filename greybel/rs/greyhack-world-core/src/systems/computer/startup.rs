use std::rc::Rc;

use greyhack_behaviour::{
    DeviceKind, FileKind, ROUTER_STARTUP_FILES, STARTUP_FILES, StartupContent, StartupRole, path,
};
use greyhack_world_modules::Dep;

use crate::storage::ComputerRepository;
use crate::systems::{FileLookup, LibraryFileService, Startup as StartupService};
use crate::{ComputerId, Node, Result, StartupFailure};

impl StartupService {
    /// Hubs have no failures (`Computer.CheckInicio`).
    pub async fn list_startup_failures(&self, computer: ComputerId) -> Result<Vec<StartupFailure>> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(Vec::new());
        };

        let files: &[(&'static str, StartupRole)] = match row.kind {
            DeviceKind::Hub => return Ok(Vec::new()),
            DeviceKind::Router | DeviceKind::Switch => &ROUTER_STARTUP_FILES,
            _ => &STARTUP_FILES,
        };
        let mut failures = Vec::new();

        for &(path, role) in files {
            let Some(file) = self.lookup.find_file(computer, path, true).await? else {
                failures.push(match role {
                    StartupRole::Kernel => StartupFailure::MissingKernelFile(path),
                    StartupRole::Graphics => StartupFailure::MissingGraphicsFile(path),
                    StartupRole::System => StartupFailure::MissingSystemFile(path),
                });
                continue;
            };
            let intact = match StartupContent::from_path(path) {
                StartupContent::Library => {
                    self.is_valid_library(&file, path::file_name(path)).await?
                }
                StartupContent::Text => !file.data().is_some_and(|data| data.is_binary()),
                StartupContent::Binary => file.data().is_some_and(|data| data.is_binary()),
            };

            if !intact {
                failures.push(StartupFailure::InvalidFile(path));
            }
        }

        Ok(failures)
    }

    /// Both the file and its library carry `name`: a link or a renamed copy of
    /// another library is not valid (`Library.IsValidLibrary`).
    pub async fn is_valid_library(&self, file: &Node, name: &str) -> Result<bool> {
        if file
            .data()
            .is_none_or(|data| data.kind != FileKind::Library)
        {
            return Ok(false);
        }

        Ok(self
            .library_files
            .find_library_of(file)
            .await?
            .is_some_and(|library| library.name() == name && file.name() == name))
    }
}

pub struct Startup {
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) library_files: Dep<LibraryFileService>,
}

impl Startup {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
    ) -> Self {
        Self {
            computer_rows,
            lookup: registry.request(),
            library_files: registry.request(),
        }
    }
}
