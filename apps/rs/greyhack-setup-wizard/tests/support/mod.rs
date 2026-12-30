use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use duplex_core::Protocol;
use egui_kittest::Harness;
use greybel_daemon_server::protocol::client::Daemon;
use greybel_doctor::{
    DaemonDescription, DaemonHost, DaemonState, DataFolder, DataFolderRole, DataFolderSource,
    Doctor, DoctorError, DoctorOptions, HookPort, TaskPolicy, UpdateResult,
};
use greyhack_setup::Platform;
use greyhack_setup::game::GameLayout;
use greyhack_setup_wizard::window::SetupWindow;

pub struct FakeGame {
    folder: PathBuf,
}

impl FakeGame {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greyhack-setup-window-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));

        std::fs::create_dir_all(folder.join("Grey Hack.app/Contents/Resources/Data/Managed"))
            .expect("the game");

        Self { folder }
    }

    pub fn write(&self, path: &str) -> &Self {
        let full = self.folder.join(path);

        std::fs::create_dir_all(full.parent().expect("a folder")).expect("the folder");
        std::fs::write(full, "").expect("the file");

        self
    }

    pub fn path(&self) -> &Path {
        &self.folder
    }

    pub fn run_setup(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_greyhack-setup"))
            .args(args)
            .arg("--game")
            .arg(&self.folder)
            .arg("--json")
            .output()
            .expect("greyhack-setup runs")
    }

    pub fn window(&self) -> Harness<'static, SetupWindow> {
        let game = GameLayout::from_folder(&self.folder).expect("the game");

        Harness::builder()
            .with_size([640.0, 900.0])
            .build_eframe(move |context| {
                SetupWindow::apply_style(&context.egui_ctx);

                SetupWindow::with_game(Platform::MacOS, game)
            })
    }

    pub fn window_with_greybel(&self, daemon_version: &str) -> Harness<'static, SetupWindow> {
        let game = GameLayout::from_folder(&self.folder).expect("the game");
        let options = DoctorOptions {
            toolchain_folder: self.folder.join("toolchains"),
            feed: greybel_toolchain::ReleaseFeed::from_url("http://127.0.0.1:9"),
            game: Some(self.folder.clone()),
            hook_port: Some(HookPort {
                port: 9,
                origin: "the test's port".to_owned(),
            }),
            cache_folder: self.folder.join("cache"),
            data_folders: [
                (DataFolderRole::Root, "data"),
                (DataFolderRole::Toolchains, "toolchains"),
                (DataFolderRole::Daemon, "data/daemon"),
                (DataFolderRole::Worlds, "data/worlds"),
            ]
            .into_iter()
            .map(|(role, path)| DataFolder {
                role,
                path: self.folder.join(path),
                source: DataFolderSource::Default,
            })
            .collect(),
            minimum_available_bytes: 0,
            ..DoctorOptions::new(Some("1.0.0"), Platform::MacOS)
        };
        let daemon = FakeDaemonHost::with_version(daemon_version);

        Harness::builder()
            .with_size([640.0, 1200.0])
            .build_eframe(move |context| {
                SetupWindow::apply_style(&context.egui_ctx);

                SetupWindow::with_game(Platform::MacOS, game)
                    .with_doctor(Doctor::new(options).with_daemon(daemon))
            })
    }
}

pub struct FakeDaemonHost {
    version: Arc<Mutex<String>>,
}

impl FakeDaemonHost {
    pub fn with_version(version: &str) -> Self {
        Self {
            version: Arc::new(Mutex::new(version.to_owned())),
        }
    }
}

impl DaemonHost for FakeDaemonHost {
    fn port(&self) -> u16 {
        1
    }

    fn describe(&self) -> Result<DaemonState, String> {
        Ok(DaemonState::Responsive(DaemonDescription {
            version: self.version.lock().expect("the version").clone(),
            pid: 1,
            daemon_majors: vec![<Daemon as Protocol>::VERSION.major],
            tasks: Vec::new(),
            toolchain_folder: None,
        }))
    }

    fn stop(&self, pid: u32) -> Result<(), DoctorError> {
        Err(DoctorError::Daemon(format!(
            "process {pid} doesn't have the run lock"
        )))
    }

    fn update(&self, version: &str, _tasks: TaskPolicy) -> Result<UpdateResult, DoctorError> {
        version.clone_into(&mut self.version.lock().expect("the version"));

        Ok(UpdateResult {
            is_replacement: true,
            version: version.to_owned(),
            pid: 2,
        })
    }
}

impl Drop for FakeGame {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
