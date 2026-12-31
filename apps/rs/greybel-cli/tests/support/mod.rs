pub mod build;
pub mod dependency_tree;
pub mod release;
pub mod world;

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_daemon_client::DaemonClient;
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::DaemonInfo;
use greybel_test_support::port::PortProbe;
use greybel_test_support::snapshot::SnapshotFolder;
use greybel_toolchain::{ReleaseArchive, ToolchainName};

pub struct Project {
    pub folder: PathBuf,
    daemon_port: String,
}

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greybel-cli-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);

        std::fs::create_dir_all(&folder).expect("creates the folder");

        for (path, content) in files {
            let path = folder.join(path);

            std::fs::create_dir_all(path.parent().expect("a folder")).expect("creates the folder");
            std::fs::write(path, content).expect("writes the file");
        }

        ProgramFolder::path();

        Self {
            folder,
            daemon_port: PortProbe::find().to_string(),
        }
    }

    pub fn run(&self, arguments: &[&str], input: &str) -> Run {
        let mut command = Command::new(ProgramFolder::greybel());

        command.env("GREYBEL_OWN_WORLD", "true");

        self.run_command(command, arguments, input)
    }

    pub fn run_in_machine_world(&self, arguments: &[&str], worlds: &Path) -> Run {
        let mut command = Command::new(ProgramFolder::greybel());

        command
            .env_remove("GREYBEL_OWN_WORLD")
            .env("GREYBEL_WORLDS", worlds);

        self.run_command(command, arguments, "")
    }

    pub fn run_in_machine_world_from(
        &self,
        folder: &Path,
        arguments: &[&str],
        worlds: Option<&str>,
    ) -> Run {
        let mut command = Command::new(ProgramFolder::greybel());

        command.env_remove("GREYBEL_OWN_WORLD");

        match worlds {
            Some(worlds) => command.env("GREYBEL_WORLDS", worlds),
            None => command.env_remove("GREYBEL_WORLDS"),
        };

        let child = self
            .configure(&mut command, arguments)
            .current_dir(folder)
            .stdin(Stdio::null())
            .spawn()
            .expect("greybel starts");

        Run(child.wait_with_output().expect("greybel ends"))
    }

    pub fn run_with_release_feed(&self, arguments: &[&str], url: &str) -> Run {
        let mut command = Command::new(ProgramFolder::greybel());

        command.env("GREYBEL_TEST_RELEASE_FEED", url);

        self.run_command(command, arguments, "")
    }

    pub fn run_program(&self, program: &Path, arguments: &[&str]) -> Run {
        let mut command = Command::new(program);

        command.env("GREYBEL_OWN_WORLD", "true");

        self.run_command(command, arguments, "")
    }

    pub fn toolchain_folder(&self) -> PathBuf {
        self.folder.with_extension("toolchains")
    }

    pub fn development_folder(&self) -> PathBuf {
        self.toolchain_folder()
            .join(ToolchainName::BUILD.split('/').collect::<PathBuf>())
    }

    pub fn release_folder(&self) -> PathBuf {
        self.toolchain_folder().join(env!("CARGO_PKG_VERSION"))
    }

    pub fn create_release_command(program: &Path) -> Command {
        let mut command = Command::new(program);

        command.env(ToolchainName::TEST_VARIABLE, env!("CARGO_PKG_VERSION"));

        command
    }

    pub fn read_daemon_info(&self) -> DaemonInfo {
        let port: u16 = self.daemon_port.parse().expect("a port");
        let access = DaemonAccess {
            port,
            token_file: self
                .folder
                .with_extension("daemon")
                .join(format!("{port}.token")),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        tokio::task::LocalSet::new().block_on(&runtime, async {
            DaemonClient::connect(&access)
                .await
                .expect("connects to the daemon")
                .info()
                .clone()
        })
    }

    /// Runs greybel in an 80 × 24 pseudo-terminal through `script`; the output is the terminal's.
    #[cfg(unix)]
    pub fn run_in_terminal(&self, arguments: &[&str]) -> Run {
        let words: Vec<String> = std::iter::once(ProgramFolder::greybel().display().to_string())
            .chain(arguments.iter().map(ToString::to_string))
            .map(|word| format!("'{word}'"))
            .collect();

        std::fs::write(
            self.path("terminal.sh"),
            format!("stty cols 80 rows 24\nexec {}\n", words.join(" ")),
        )
        .expect("writes the script");

        let mut command = Command::new("script");

        if cfg!(target_os = "macos") {
            command.args(["-q", "/dev/null", "sh", "terminal.sh"]);
        } else {
            command.args(["-qec", "sh terminal.sh", "/dev/null"]);
        }

        command.env("GREYBEL_OWN_WORLD", "true");

        self.run_command(command, &[], "")
    }

    pub fn spawn(&self, arguments: &[&str]) -> Child {
        self.spawn_command(Command::new(ProgramFolder::greybel()), arguments)
    }

    pub fn spawn_command(&self, mut command: Command, arguments: &[&str]) -> Child {
        command
            .env("GREYBEL_OWN_WORLD", "true")
            .env("GREYBEL_NO_BROWSER", "1");

        self.configure(&mut command, arguments)
            .spawn()
            .expect("greybel starts")
    }

    /// The default feed refuses connections, so tests never download a release.
    pub fn run_command(&self, mut command: Command, arguments: &[&str], input: &str) -> Run {
        let mut child = self
            .configure(&mut command, arguments)
            .spawn()
            .expect("greybel starts");

        child
            .stdin
            .take()
            .expect("an input")
            .write_all(input.as_bytes())
            .expect("writes the input");

        Run(child.wait_with_output().expect("greybel ends"))
    }

    fn configure<'c>(&self, command: &'c mut Command, arguments: &[&str]) -> &'c mut Command {
        if command
            .get_envs()
            .all(|(key, _)| key != "GREYBEL_TEST_RELEASE_FEED")
        {
            command.env("GREYBEL_TEST_RELEASE_FEED", "http://127.0.0.1:9");
        }

        if command
            .get_envs()
            .all(|(key, _)| key != "GREYBEL_MCP_TOOLS")
        {
            command.env_remove("GREYBEL_MCP_TOOLS");
        }

        command
            .env("GREYBEL_DAEMON_PORT", &self.daemon_port)
            .env("GREYBEL_DAEMON_IDLE_TIMEOUT", "5")
            .env(
                "GREYBEL_DAEMON_FOLDER",
                self.folder.with_extension("daemon"),
            )
            .env(
                "GREYBEL_TOOLCHAINS",
                self.folder.with_extension("toolchains"),
            )
            .args(arguments)
            .env_remove("GREYBEL_PROFILE")
            .current_dir(&self.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
    }

    pub fn path(&self, path: impl AsRef<Path>) -> PathBuf {
        self.folder.join(path)
    }

    pub fn read(&self, path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(self.folder.join(path)).expect("reads the file")
    }

    pub fn read_manifest(&self, path: impl AsRef<Path>) -> greybel_project::Manifest {
        greybel_project::Manifest::parse(&self.read(path)).expect("a manifest")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_dir_all(self.folder.with_extension("daemon"));
        let _ = std::fs::remove_dir_all(self.toolchain_folder());
    }
}

/// Other packages build these programs with different features concurrently, so each test uses one build.
pub struct ProgramFolder;

impl ProgramFolder {
    const LINK_ATTEMPTS: u32 = 50;
    const LINK_RETRY: std::time::Duration = std::time::Duration::from_millis(100);

    pub fn path() -> &'static Path {
        static FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

        FOLDER.get_or_init(|| {
            ProgramBuild::build();

            let cargo_folder = Path::new(env!("CARGO_BIN_EXE_greybel"))
                .parent()
                .expect("the programs' folder");
            let target = cargo_folder.parent().expect("Cargo's target folder");
            let mut hasher = DefaultHasher::new();

            for name in ReleaseArchive::PROGRAMS {
                let metadata = Self::retry(|| {
                    std::fs::metadata(ReleaseArchive::resolve_program_path(cargo_folder, name))
                });

                (name, metadata.len(), metadata.modified().ok()).hash(&mut hasher);
            }

            SnapshotFolder::new(&target.join("tmp").join("greybel-cli"), "programs").resolve(
                hasher.finish(),
                |partial| {
                    for name in ReleaseArchive::PROGRAMS {
                        let program = ReleaseArchive::resolve_program_path(cargo_folder, name);
                        let link = ReleaseArchive::resolve_program_path(partial, name);

                        Self::retry(|| {
                            std::fs::hard_link(&program, &link)
                                .or_else(|_| std::fs::copy(&program, &link).map(drop))
                        });
                    }
                },
            )
        })
    }

    pub fn greybel() -> PathBuf {
        ReleaseArchive::resolve_program_path(Self::path(), "greybel")
    }

    /// Cargo replaces a program by removing it first.
    fn retry<T>(action: impl Fn() -> std::io::Result<T>) -> T {
        for _ in 1..Self::LINK_ATTEMPTS {
            if let Ok(value) = action() {
                return value;
            }

            std::thread::sleep(Self::LINK_RETRY);
        }

        action().expect("Cargo's program is readable")
    }
}

struct ProgramBuild;

impl ProgramBuild {
    fn build() {
        static BUILD: std::sync::Once = std::sync::Once::new();

        BUILD.call_once(|| {
            let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("the crate is in the workspace");
            let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
                .current_dir(workspace)
                .args([
                    "build",
                    "--quiet",
                    "--package",
                    "greybel-daemon",
                    "--package",
                    "greybel-runtime-stdio",
                    "--package",
                    "greybel-builder-stdio",
                    "--package",
                    "greybel-doctor-stdio",
                    "--package",
                    "greyhack-world-server",
                    "--package",
                    "greyhack-game-watch-stdio",
                    "--package",
                    "greybel-lsp-stdio",
                ])
                .status()
                .expect("cargo runs");

            assert!(status.success(), "the programs build");
        });
    }
}

pub struct Run(Output);

impl Run {
    pub fn success(&self) -> bool {
        self.0.status.success()
    }

    pub fn code(&self) -> Option<i32> {
        self.0.status.code()
    }

    pub fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    pub fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.0.stderr).into_owned()
    }
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}\nstdout:\n{}\nstderr:\n{}",
            self.0.status,
            self.stdout(),
            self.stderr()
        )
    }
}
