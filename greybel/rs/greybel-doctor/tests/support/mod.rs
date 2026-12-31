pub mod daemon;
pub mod feed;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_doctor::{
    Check, CheckId, CheckState, DataFolder, DataFolderRole, DataFolderSource, Doctor,
    DoctorOptions, DoctorReport, Fix, HookPort, SetupSource, TaskPolicy,
};
use greybel_test_support::port::PortProbe;
use greybel_toolchain::{ReleaseArchive, ReleaseFeed};
use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::hook::MessageHook;
use greyhack_setup::{BepInExSource, Downloader, HookSource, Platform, SetupResult};

use self::daemon::FakeDaemonHost;

pub const VERSION: &str = "1.0.0";

pub struct Fixture {
    folder: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greybel-doctor-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);

        std::fs::create_dir_all(folder.join("programs")).expect("the program folder");
        std::fs::create_dir_all(folder.join("game/Grey Hack.app/Contents/Resources/Data/Managed"))
            .expect("the game");

        Self { folder }
    }

    pub fn path(&self, path: &str) -> PathBuf {
        path.split('/')
            .fold(self.folder.clone(), |folder, part| folder.join(part))
    }

    pub fn write(&self, path: &str, text: &str) -> &Self {
        let path = self.folder.join(path);

        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, text).expect("the file");

        self
    }

    pub fn add_programs(&self) -> &Self {
        for name in ReleaseArchive::PROGRAMS {
            self.write(
                &format!("programs/{name}{}", std::env::consts::EXE_SUFFIX),
                "a program",
            );
        }

        self
    }

    pub fn add_toolchain(&self, version: &str) -> &Self {
        for name in ReleaseArchive::PROGRAMS {
            self.write(
                &format!(
                    "toolchains/{version}/{name}{}",
                    std::env::consts::EXE_SUFFIX
                ),
                "a program",
            );
        }

        self
    }

    #[cfg(unix)]
    pub fn add_version_programs(&self, version: &str) -> &Self {
        use std::os::unix::fs::PermissionsExt as _;

        for name in ReleaseArchive::PROGRAMS {
            let path = format!("programs/{name}");

            self.write(&path, &format!("#!/bin/sh\necho \"{name} {version}\"\n"));
            std::fs::set_permissions(self.path(&path), std::fs::Permissions::from_mode(0o755))
                .expect("makes the program executable");
        }

        self
    }

    pub fn create_options(&self) -> DoctorOptions {
        DoctorOptions {
            program_folder: Some(self.path("programs")),
            toolchain_folder: self.path("toolchains"),
            feed: ReleaseFeed::from_url(&format!("http://127.0.0.1:{}", PortProbe::find())),
            game: Some(self.path("game")),
            hook_port: Some(HookPort {
                port: PortProbe::find(),
                origin: "the test's port".to_owned(),
            }),
            cache_folder: self.path("cache"),
            data_folders: self.create_data_folders(),
            minimum_available_bytes: 0,
            ..DoctorOptions::new(Some(VERSION), Platform::MacOS)
        }
    }

    pub fn create_data_folders(&self) -> Vec<DataFolder> {
        [
            (DataFolderRole::Root, "data"),
            (DataFolderRole::Toolchains, "toolchains"),
            (DataFolderRole::Daemon, "data/daemon"),
            (DataFolderRole::Worlds, "data/worlds"),
        ]
        .into_iter()
        .map(|(role, path)| DataFolder {
            role,
            path: self.path(path),
            source: DataFolderSource::Default,
        })
        .collect()
    }

    pub fn create_doctor(&self, options: DoctorOptions, daemon: FakeDaemonHost) -> Doctor {
        Doctor::new(options)
            .with_daemon(daemon)
            .with_source(FakeSource {
                folder: self.path("sources"),
            })
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub struct FakeSource {
    folder: PathBuf,
}

impl SetupSource for FakeSource {
    fn bepinex(&self, _major: BepInExMajor) -> BepInExSource {
        let path = self.folder.join("BepInEx.zip");

        std::fs::create_dir_all(&self.folder).expect("the folder");

        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).expect("the archive"));

        zip.start_file(
            "BepInEx/core/BepInEx.dll",
            zip::write::SimpleFileOptions::default(),
        )
        .expect("an entry");
        zip.write_all(b"").expect("its content");
        zip.finish().expect("the archive");

        BepInExSource::Archive(path)
    }

    fn hook(&self, _downloader: &Downloader) -> SetupResult<HookSource> {
        let path = self.folder.join(format!(
            "{}.dll",
            MessageHook::resolve_assembly_name(BepInExMajor::Stable)
        ));

        std::fs::create_dir_all(&self.folder).expect("the folder");
        std::fs::write(&path, "").expect("the hook");

        Ok(HookSource::Assembly(path))
    }
}

pub trait ReportAssertion {
    fn expect_check(&self, id: CheckId) -> &Check;

    fn expect_state(&self, id: CheckId, state: CheckState) -> &Check;
}

impl ReportAssertion for DoctorReport {
    fn expect_check(&self, id: CheckId) -> &Check {
        self.find(id)
            .unwrap_or_else(|| panic!("the report has {id:?}: {self:#?}"))
    }

    fn expect_state(&self, id: CheckId, state: CheckState) -> &Check {
        let check = self.expect_check(id);

        assert_eq!(check.state, state, "{check:#?}");

        check
    }
}

pub fn apply_fix(doctor: &Doctor, id: CheckId) -> DoctorReport {
    let report = doctor.check();
    let fix: Fix = report
        .expect_check(id)
        .fix
        .clone()
        .unwrap_or_else(|| panic!("{id:?} has a fix: {report:#?}"));

    doctor
        .apply(&fix, TaskPolicy::Retain, &mut |_| {})
        .unwrap_or_else(|error| panic!("{} applies: {error}", fix.id()));

    doctor.check()
}
