use std::path::Path;

use greybel_daemon_server::protocol::{client, server};

pub struct ProgramStandIn;

impl ProgramStandIn {
    pub const ENDPOINT_SERVICE: client::Program = client::Program::WorldServer;
    const EXAMPLES: [(&str, client::Program); 3] = [
        ("task-reporter", Self::TASK_REPORTER),
        ("relayed-builder", Self::RELAYED_BUILDER),
        ("endpoint-service", Self::ENDPOINT_SERVICE),
    ];
    pub const RELAYED_BUILDER: client::Program = client::Program::Builder;
    pub const TASK_REPORTER: client::Program = client::Program::Runtime;

    /// Uses a new file because macOS cannot start an executable overwritten in place.
    pub fn install(examples: &Path, version_folder: &Path) {
        for (example, program) in Self::EXAMPLES {
            Self::install_example(examples, version_folder, example, program);
        }
    }

    pub fn install_example(
        examples: &Path,
        version_folder: &Path,
        example: &str,
        program: client::Program,
    ) {
        let path = version_folder.join(Self::platform_executable_name(program));
        let _ = std::fs::remove_file(&path);

        std::fs::copy(
            examples.join(format!("{example}{}", std::env::consts::EXE_SUFFIX)),
            &path,
        )
        .expect("copies the example");
    }

    pub fn platform_executable_name(program: client::Program) -> String {
        server::Program::from(program).platform_executable_name()
    }
}
