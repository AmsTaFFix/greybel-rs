//! Steam must be logged in.

use std::collections::hash_map::DefaultHasher;
use std::ffi::OsStr;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Lines};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use greyhack_message_hook_client::{Client, ClientOptions};
use typecast_core::Decode;
use typecast_json::{Json, JsonReader};

use super::GameConnection;
use super::display::GameDisplay;
use crate::snapshot::SnapshotFolder;

const STOP_TIME: Duration = Duration::from_secs(10);
const CONNECT_TIME: Duration = Duration::from_secs(30);
pub const RUN_TIME: Duration = Duration::from_secs(60);
const LOG_TAIL: usize = 80;
/// Matches the game group's nextest concurrency.
const COPIES: usize = 4;

pub struct Game {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    port: u16,
    test_port: u16,
    log: PathBuf,
    #[expect(dead_code, reason = "only retains the copy's lock")]
    copy: Option<GameCopy>,
}

impl Game {
    #[must_use]
    pub fn start(folder: impl AsRef<Path>) -> Self {
        Self::start_with_display(folder, GameDisplay::None)
    }

    #[must_use]
    pub fn start_with_display(folder: impl AsRef<Path>, display: GameDisplay) -> Self {
        let folder = folder.as_ref();

        if std::env::var("GREYHACK_TEST_REUSE").is_ok_and(|value| value == "0") {
            Self::start_process(folder, display)
        } else {
            Self::start_session(folder, display)
        }
    }

    fn start_session(folder: &Path, display: GameDisplay) -> Self {
        let major = Self::read_bepinex_major();
        let copy = GameCopy::acquire(folder, &major, display);
        let mut tool = Tool::<GameConnection>::start(
            folder,
            [
                OsStr::new("game"),
                OsStr::new("start"),
                OsStr::new("--bepinex"),
                OsStr::new(&major),
                OsStr::new("--work-folder"),
                copy.folder().as_os_str(),
                OsStr::new("--display"),
                OsStr::new(display.name()),
            ],
        );

        tool.stdin.take();

        let status = tool.child.wait().expect("the session command finishes");

        assert!(status.success(), "the session command failed ({status})");

        Self {
            child: None,
            stdin: None,
            port: tool.connection.port,
            test_port: tool.connection.test_port,
            log: PathBuf::from(tool.connection.log),
            copy: Some(copy),
        }
    }

    fn start_process(folder: &Path, display: GameDisplay) -> Self {
        Self::start_process_with_features(folder, display, None)
    }

    /// `features` are names as greyhack-setup's `--features` takes them; an empty list enables none.
    fn start_process_with_features(
        folder: &Path,
        display: GameDisplay,
        features: Option<&[&str]>,
    ) -> Self {
        let major = Self::read_bepinex_major();
        let copy_name = display.copy_name(&major, 0);
        let work_folder = if features.is_some() {
            folder.join(format!("{copy_name}-features"))
        } else {
            folder.join(copy_name)
        };

        Self::start_process_in(folder, &work_folder, &major, display, features, None)
    }

    /// Without `port`, the tool selects a free one.
    fn start_process_in(
        folder: &Path,
        work_folder: &Path,
        major: &str,
        display: GameDisplay,
        features: Option<&[&str]>,
        port: Option<&str>,
    ) -> Self {
        let mut arguments = vec![
            OsStr::new("game"),
            OsStr::new("run"),
            OsStr::new("--bepinex"),
            OsStr::new(major),
            OsStr::new("--work-folder"),
            work_folder.as_os_str(),
            OsStr::new("--display"),
            OsStr::new(display.name()),
        ];

        if let Some(port) = port {
            arguments.extend([OsStr::new("--port"), OsStr::new(port)]);
        }

        if let Some(features) = features {
            arguments.push(OsStr::new("--features"));
            arguments.extend(features.iter().map(OsStr::new));
        }

        let mut tool = Tool::<GameConnection>::start(folder, arguments);

        Self {
            stdin: tool.stdin.take(),
            port: tool.connection.port,
            test_port: tool.connection.test_port,
            log: PathBuf::from(tool.connection.log),
            child: Some(tool.child),
            copy: None,
        }
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn test_port(&self) -> u16 {
        self.test_port
    }

    pub async fn start_with_player(folder: impl AsRef<Path>) -> (Self, Client) {
        Self::start_with_display_and_player(folder, GameDisplay::None).await
    }

    pub async fn start_with_display_and_player(
        folder: impl AsRef<Path>,
        display: GameDisplay,
    ) -> (Self, Client) {
        let mut game = Self::start_with_display(folder, display);
        let client = game.connect_player().await;

        (game, client)
    }

    pub async fn start_process_with_display_and_player_and_features(
        folder: impl AsRef<Path>,
        display: GameDisplay,
        features: &[&str],
    ) -> (Self, Client) {
        let mut game = Self::start_process_with_features(folder.as_ref(), display, Some(features));
        let client = game.connect_player().await;

        (game, client)
    }

    /// Starts a separate game process, `<name>` in `folder`, because a shared game cannot end its player session.
    /// Port 0 selects a free message-hook port.
    pub async fn start_own_with_player(
        folder: impl AsRef<Path>,
        name: &str,
        display: GameDisplay,
        port: u16,
    ) -> (Self, Client) {
        let folder = folder.as_ref();
        let major = Self::read_bepinex_major();
        let copy_name = display.copy_name(&major, 0);
        let mut game = Self::start_process_in(
            folder,
            &folder.join(format!("{copy_name}-{name}")),
            &major,
            display,
            None,
            Some(&port.to_string()),
        );
        let client = game.connect_player().await;

        (game, client)
    }

    pub async fn connect_player(&mut self) -> Client {
        let deadline = Instant::now() + CONNECT_TIME;

        while Instant::now() < deadline {
            self.assert_alive();

            let options = ClientOptions {
                connect_attempts: 1,
                request_timeout: Duration::from_secs(5),
                ..ClientOptions::with_port(self.port)
            };

            if let Ok(client) = Client::connect(options).await {
                if client
                    .health_check()
                    .await
                    .is_ok_and(|status| status.has_player_client)
                {
                    return client;
                }

                client.shutdown().await;
            }

            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        panic!("the plugin reported no player within {CONNECT_TIME:?}");
    }

    pub fn assert_alive(&mut self) {
        if let Some(child) = self.child.as_mut()
            && let Some(status) = child.try_wait().expect("the tool's status reads")
        {
            panic!("greyhack-test-support exited with {status} while the game ran");
        }
    }

    fn read_bepinex_major() -> String {
        let major = std::env::var("BEPINEX").unwrap_or_else(|_| "5".to_owned());

        assert!(
            major == "5" || major == "6",
            "BEPINEX names BepInEx 5 or 6, not {major}"
        );

        major
    }

    fn print_log(&self) {
        let Ok(file) = File::open(&self.log) else {
            eprintln!("the game wrote no log at {}", self.log.display());

            return;
        };
        let lines: Vec<String> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter(|line| {
                !line.contains("Shader")
                    && !line.contains("#pragma")
                    && !line.contains("subshaders")
            })
            .collect();

        eprintln!("the end of the game's log ({}):", self.log.display());
        for line in &lines[lines.len().saturating_sub(LOG_TAIL)..] {
            eprintln!("{line}");
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            self.stdin.take();

            let deadline = Instant::now() + STOP_TIME;

            while child.try_wait().ok().flatten().is_none() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
            }

            let _ = child.kill();
            let _ = child.wait();
        }

        if std::thread::panicking() {
            self.print_log();
        }
    }
}

struct GameCopy {
    folder: PathBuf,
    #[expect(dead_code, reason = "retains the copy's file lock")]
    lock: File,
}

impl GameCopy {
    fn acquire(folder: &Path, major: &str, display: GameDisplay) -> Self {
        let copies = std::env::var("GREYHACK_TEST_COPIES")
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|&copies: &usize| copies > 0)
            .unwrap_or(COPIES);
        let lock = |index: usize| {
            let work_folder = folder.join(display.copy_name(major, index));

            std::fs::create_dir_all(&work_folder).expect("the copy's work folder is created");

            let lock =
                File::create(work_folder.join("test.lock")).expect("the copy's test lock opens");

            (work_folder, lock)
        };

        for index in 0..copies {
            let (work_folder, file) = lock(index);

            if file.try_lock().is_ok() {
                eprintln!("the test takes {}", work_folder.display());

                return Self {
                    folder: work_folder,
                    lock: file,
                };
            }
        }

        let (work_folder, file) = lock(std::process::id() as usize % copies);

        file.lock().expect("the copy's test lock is taken");
        eprintln!("the test takes {} after waiting", work_folder.display());

        Self {
            folder: work_folder,
            lock: file,
        }
    }

    fn folder(&self) -> &Path {
        &self.folder
    }
}

/// `greyhack-test-support` with the connection its first output line reports: [`GameConnection`] for `game run` and
/// `game start`, [`ProxyConnection`](super::ProxyConnection) for `proxy`.
pub struct Tool<C> {
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    pub connection: C,
    pub output: Lines<BufReader<ChildStdout>>,
}

impl<C: Decode<Json>> Tool<C> {
    pub fn start<I, S>(folder: &Path, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut child = Self::create_command(folder, arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("greyhack-test-support starts");
        let stdin = child.stdin.take();
        let mut output = BufReader::new(child.stdout.take().expect("the tool's output")).lines();
        let Some(Ok(line)) = output.next() else {
            let status = child.wait().expect("the tool's status reads");

            panic!("greyhack-test-support didn't start ({status}); its error is above");
        };
        let connection = Self::read_connection(&line);

        Self {
            child,
            stdin,
            connection,
            output,
        }
    }

    fn read_connection(line: &str) -> C {
        let mut reader = JsonReader::new(line.as_bytes());
        let connection = C::decode(&mut reader).unwrap_or_else(|error| {
            panic!("greyhack-test-support wrote no connection ({error}): {line}")
        });

        reader.verify_end().unwrap_or_else(|error| {
            panic!("greyhack-test-support wrote more than a connection ({error}): {line}")
        });

        connection
    }

    fn create_command<I, S>(folder: &Path, arguments: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = Command::new("dotnet");

        command.arg(Self::build(folder)).args(arguments);

        command
    }

    fn build(folder: &Path) -> &'static Path {
        static TOOL: OnceLock<PathBuf> = OnceLock::new();

        TOOL.get_or_init(|| {
            let output = folder.join("greyhack-test-support");

            std::fs::create_dir_all(&output).expect("the tool's output folder is created");

            let lock = File::create(output.join(".lock")).expect("the tool's lock file opens");

            lock.lock().expect("the tool's lock is taken");

            let project = Path::new(concat!(
                env!("GREYBEL_DOTNET"),
                "/greyhack-test-support/src"
            ));
            let status = Command::new("dotnet")
                .args(["build", "--nologo", "-v", "q", "-o"])
                .arg(&output)
                .arg(project)
                .stdout(Stdio::null())
                .status()
                .expect("dotnet runs");

            assert!(
                status.success(),
                "dotnet build of {} failed",
                project.display()
            );

            // Another test process rebuilding the shared output rewrites its files, and a game session started from a
            // copy outlives the test process that started it.
            SnapshotFolder::new(folder, "greyhack-test-support")
                .resolve(Self::hash_folder(&output), |copy| {
                    Self::copy_folder(&output, copy)
                })
                .join("greyhack-test-support.dll")
        })
    }

    fn hash_folder(folder: &Path) -> u64 {
        let mut hasher = DefaultHasher::new();
        let mut entries: Vec<_> = std::fs::read_dir(folder)
            .expect("the tool's output lists")
            .map(|entry| entry.expect("the tool's output lists"))
            .filter(|entry| entry.file_name() != ".lock")
            .collect();

        entries.sort_by_key(std::fs::DirEntry::file_name);

        for entry in entries {
            let path = entry.path();

            entry.file_name().hash(&mut hasher);

            if path.is_dir() {
                Self::hash_folder(&path).hash(&mut hasher);
            } else {
                std::fs::read(&path)
                    .expect("the tool's file reads")
                    .hash(&mut hasher);
            }
        }

        hasher.finish()
    }

    fn copy_folder(source: &Path, target: &Path) {
        std::fs::create_dir_all(target).expect("the copy's folder is created");

        for entry in std::fs::read_dir(source).expect("the tool's output lists") {
            let entry = entry.expect("the tool's output lists");
            let path = entry.path();
            let destination = target.join(entry.file_name());

            if entry.file_name() == ".lock" {
                continue;
            }

            if path.is_dir() {
                Self::copy_folder(&path, &destination);
            } else {
                std::fs::copy(&path, &destination).expect("the tool's file copies");
            }
        }
    }
}
