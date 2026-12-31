use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use greybel_daemon_client::{DaemonCommand, ProgramLauncher};
use greybel_daemon_server::DaemonAccess;

use crate::examples::ExampleFolder;
use crate::port::PortProbe;

pub struct TestProgramFolder {
    examples: &'static ExampleFolder,
}

impl TestProgramFolder {
    pub const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
    pub const VERSION: &str = "0.0.1";

    pub fn instance() -> &'static Self {
        static FOLDER: OnceLock<TestProgramFolder> = OnceLock::new();

        FOLDER.get_or_init(Self::build)
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        self.examples.folder()
    }

    #[must_use]
    pub fn program(&self, program: &str) -> PathBuf {
        self.examples.program(program)
    }

    #[must_use]
    pub fn launcher(&self) -> ProgramLauncher {
        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: self.examples.process_folder().join(format!("{port}.token")),
        };
        let store = self.examples.create_store(Self::VERSION);

        ProgramLauncher::new(
            access,
            DaemonCommand::new(
                store
                    .join(Self::VERSION)
                    .join(format!("greybel-daemon{}", std::env::consts::EXE_SUFFIX)),
                [OsString::from("--toolchains"), store.into_os_string()],
                Self::IDLE_TIMEOUT,
            ),
        )
    }

    fn build() -> Self {
        Self {
            examples: ExampleFolder::instance(),
        }
    }
}
