pub mod machine;

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

pub const MACHINE_CONFIG: &str = r#"
[machines.windows]
provider = "parallels"
system = "windows"
id = "{5132b539-431d-41a8-b212-9573b3a00fd1}"
repository = 'C:\src\greybel-rs'

[machines.linux]
provider = "parallels"
system = "linux"
id = "Ubuntu 24.04"
repository = "/home/me/src/greybel-rs"
user = "me"
"#;

pub struct TestRepository {
    pub folder: TempDir,
}

impl TestRepository {
    pub fn new() -> Self {
        let repository = Self {
            folder: tempfile::tempdir().expect("a temporary folder"),
        };

        repository.run_git(&["init", "--quiet"]);
        repository.run_git(&["config", "user.email", "test@example.com"]);
        repository.run_git(&["config", "user.name", "Test"]);
        repository.write("tracked.txt", "first");
        repository.run_git(&["add", "tracked.txt"]);
        repository.run_git(&["commit", "--quiet", "-m", "first"]);

        repository
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path().join(name), text).expect("a written file");
    }

    pub fn run_git(&self, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(self.path())
            .args(arguments)
            .output()
            .expect("git runs");

        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }
}
