use std::path::{Path, PathBuf};

use greybel_toolchain::ReleaseArchive;

pub struct ProgramFolder {
    folder: PathBuf,
}

impl ProgramFolder {
    pub fn create(name: &str, version: &str) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "greybel-toolchain-programs-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let programs = Self { folder };

        std::fs::create_dir_all(&programs.folder).expect("creates the folder");

        for program in ReleaseArchive::PROGRAMS {
            programs.write(program, version);
        }

        programs
    }

    pub fn create_script(program: &str, version: &str) -> String {
        format!("#!/bin/sh\necho \"{program} {version}\"\n")
    }

    pub fn path(&self) -> &Path {
        &self.folder
    }

    pub fn write(&self, program: &str, version: &str) {
        self.write_script(program, &Self::create_script(program, version));
    }

    /// A running script cannot be overwritten in place on some platforms.
    pub fn write_script(&self, program: &str, script: &str) {
        let path = ReleaseArchive::resolve_program_path(&self.folder, program);
        let copy = path.with_extension("new");

        std::fs::write(&copy, script).expect("writes the program");
        Self::make_executable(&copy);
        std::fs::rename(&copy, &path).expect("moves the program into place");
    }

    #[cfg(unix)]
    fn make_executable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .expect("makes the program executable");
    }

    #[cfg(not(unix))]
    fn make_executable(_path: &Path) {}
}

impl Drop for ProgramFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
