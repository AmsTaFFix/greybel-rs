use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greybel_toolchain::ReleaseArchive;

use crate::snapshot::SnapshotFolder;

/// Cargo's executables of the examples tests start, linked into one folder under a program name each, since Cargo's
/// build folder layout differs between Cargo versions.
///
/// Every test builds the same examples in one `cargo build`: builds of different packages unify different features,
/// so they would replace each other's executables while tests start them. The folder is a
/// [`SnapshotFolder`] in `<target>/tmp/greybel-examples/`, since nextest runs each test in its own process.
pub struct ExampleFolder {
    folder: PathBuf,
    process_folder: PathBuf,
}

/// The package, the example, and the program name it gets in the folder.
pub type ExampleProgram = (&'static str, &'static str, &'static str);

const EXAMPLES: [ExampleProgram; 10] = [
    ("greybel-daemon-server", "example-daemon", "greybel-daemon"),
    ("greybel-daemon-server", "example-daemon", "example-daemon"),
    (
        "greybel-daemon-server",
        "endpoint-service",
        "endpoint-service",
    ),
    (
        "greybel-daemon-server",
        "shutdown-service",
        "shutdown-service",
    ),
    (
        "greybel-daemon-server",
        "relayed-builder",
        "relayed-builder",
    ),
    ("greybel-daemon-server", "task-reporter", "task-reporter"),
    ("greybel-daemon-server", "older-daemon", "older-daemon"),
    ("greybel-runtime", "stdio-runtime", "greybel-runtime"),
    ("greybel-builder", "stdio-builder", "greybel-builder"),
    (
        "greyhack-world-host",
        "world-server",
        "greyhack-world-server",
    ),
];

impl ExampleFolder {
    const BUILDER_FEATURES: &str = "greybel-builder/game";
    const LINK_ATTEMPTS: u32 = 50;
    const LINK_RETRY: Duration = Duration::from_millis(100);
    const PACKAGE_VARIABLES: [&str; 9] = [
        "CARGO_PKG_",
        "CARGO_MANIFEST_",
        "CARGO_CRATE_NAME",
        "CARGO_BIN_",
        "CARGO_PRIMARY_PACKAGE",
        "CARGO_TARGET_TMPDIR",
        "CARGO_RUSTC_CURRENT_DIR",
        "OUT_DIR",
        "NEXTEST",
    ];

    pub fn instance() -> &'static Self {
        static FOLDER: OnceLock<ExampleFolder> = OnceLock::new();

        FOLDER.get_or_init(|| Self::build("examples", &EXAMPLES))
    }

    fn build(name: &str, examples: &[ExampleProgram]) -> Self {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the crate is in the workspace");
        let executables = Self::build_executables(workspace, examples);
        let parent = Self::find_target(workspace)
            .join("tmp")
            .join("greybel-examples");

        Self::with_executables(&parent, name, &executables)
    }

    #[must_use]
    pub fn with_executables(parent: &Path, name: &str, executables: &[(String, PathBuf)]) -> Self {
        let folder =
            SnapshotFolder::new(parent, name).resolve(Self::hash(executables), |partial| {
                for (program, executable) in executables {
                    Self::link(
                        executable,
                        &partial.join(format!("{program}{}", std::env::consts::EXE_SUFFIX)),
                    );
                }
            });
        let process_folder = Self::create_process_folder(&parent.join("processes").join(name));

        Self {
            folder,
            process_folder,
        }
    }

    /// The process start time distinguishes toolchains from different builds when process ids are reused.
    fn create_process_folder(processes: &Path) -> PathBuf {
        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let process_folder = processes.join(format!("{}-{start}", std::process::id()));

        SnapshotFolder::remove_stale(processes, "", &process_folder);
        std::fs::create_dir_all(&process_folder).expect("the process folder is created");

        process_folder
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// A folder only this test process uses, for files such as a daemon's token file.
    #[must_use]
    pub fn process_folder(&self) -> &Path {
        &self.process_folder
    }

    #[must_use]
    pub fn create_store(&self, version: &str) -> PathBuf {
        static STORES: Mutex<()> = Mutex::new(());

        let _store = STORES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let store = self.process_folder.join("toolchains");
        let folder = store.join(version.split('/').collect::<PathBuf>());

        if !folder.is_dir() {
            let copy = store.join(format!(".{}", version.replace('/', "-")));
            let _ = std::fs::remove_dir_all(&copy);

            std::fs::create_dir_all(&copy).expect("the version's folder is created");

            // Tests store files of their own in the folder too.
            for entry in std::fs::read_dir(&self.folder).expect("the examples are listed") {
                let entry = entry.expect("an example");

                if entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
                    Self::link(&entry.path(), &copy.join(entry.file_name()));
                }
            }

            for program in ReleaseArchive::PROGRAMS {
                let path = ReleaseArchive::resolve_program_path(&copy, program);

                if !path.exists() {
                    Self::link(&self.program("example-daemon"), &path);
                }
            }

            std::fs::create_dir_all(folder.parent().expect("the store"))
                .expect("the store is created");
            std::fs::rename(&copy, &folder).expect("the version's folder is moved into place");
        }

        store
    }

    #[must_use]
    pub fn program(&self, program: &str) -> PathBuf {
        self.folder
            .join(format!("{program}{}", std::env::consts::EXE_SUFFIX))
    }

    /// The program names and executables `cargo build` reports for `examples`.
    fn build_executables(workspace: &Path, examples: &[ExampleProgram]) -> Vec<(String, PathBuf)> {
        let mut command = Self::create_cargo(workspace);

        command.args([
            "build",
            "--quiet",
            "--message-format=json",
            "--features",
            Self::BUILDER_FEATURES,
        ]);

        for (index, (package, example, _)) in examples.iter().enumerate() {
            if examples[..index]
                .iter()
                .all(|(_, other, _)| other != example)
            {
                command.args(["--package", package, "--example", example]);
            }
        }

        let output = command.output().expect("cargo runs");

        assert!(
            output.status.success(),
            "the examples build: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let executables: Vec<PathBuf> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter_map(|message| Some(PathBuf::from(message["executable"].as_str()?)))
            .collect();

        examples
            .iter()
            .map(|(_, example, program)| {
                let executable = executables
                    .iter()
                    .find(|executable| {
                        executable.file_stem().and_then(|stem| stem.to_str()) == Some(example)
                    })
                    .unwrap_or_else(|| {
                        panic!("cargo reports no executable of the example {example}")
                    });

                ((*program).to_owned(), executable.clone())
            })
            .collect()
    }

    fn find_target(workspace: &Path) -> PathBuf {
        let output = Self::create_cargo(workspace)
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .output()
            .expect("cargo runs");
        let metadata: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");

        PathBuf::from(
            metadata["target_directory"]
                .as_str()
                .expect("cargo metadata names the target directory"),
        )
    }

    /// Cargo without the variables it gave the test process: build scripts rerun when they change (ring's reads
    /// `CARGO_PKG_NAME`), so each test crate's build would rebuild the examples of the others.
    fn create_cargo(workspace: &Path) -> Command {
        let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));

        command.current_dir(workspace);

        for (key, _) in std::env::vars_os() {
            let key = key.to_string_lossy();

            if Self::PACKAGE_VARIABLES
                .iter()
                .any(|prefix| key.starts_with(prefix))
            {
                command.env_remove(&*key);
            }
        }

        command
    }

    /// Identifies a build by its executables' contents: Cargo copies them anew, with a new modification time, on
    /// every build.
    fn hash(executables: &[(String, PathBuf)]) -> u64 {
        let mut hasher = DefaultHasher::new();

        for (program, executable) in executables {
            program.hash(&mut hasher);
            Self::read_executable(executable).hash(&mut hasher);
        }

        hasher.finish()
    }

    /// Cargo replaces an example's executable even when it is fresh, while other test processes read it.
    fn read_executable(executable: &Path) -> Vec<u8> {
        for _ in 0..Self::LINK_ATTEMPTS {
            if let Ok(content) = std::fs::read(executable) {
                return content;
            }

            std::thread::sleep(Self::LINK_RETRY);
        }

        panic!("{} can't be read", executable.display());
    }

    /// Hard links survive builds replacing the examples, and need no space of their own.
    fn link(executable: &Path, link: &Path) {
        for _ in 0..Self::LINK_ATTEMPTS {
            if std::fs::hard_link(executable, link).is_ok()
                || std::fs::copy(executable, link).is_ok()
            {
                return;
            }

            std::thread::sleep(Self::LINK_RETRY);
        }

        panic!("{} can't be linked", executable.display());
    }
}
