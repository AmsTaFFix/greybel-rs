use greybel_doctor::{
    CheckId, CheckState, DataFolder, DataFolderRole, DataFolderSource, DoctorOptions,
};

use crate::support::daemon::FakeDaemonHost;
use crate::support::{Fixture, ReportAssertion};

struct DataFolderReport;

impl DataFolderReport {
    fn check(fixture: &Fixture, options: DoctorOptions) -> (CheckState, String, Option<String>) {
        let report = fixture
            .create_doctor(options, FakeDaemonHost::new_absent())
            .check();
        let check = report.expect_check(CheckId::DataFolder);

        (check.state, check.detail.clone(), check.manual.clone())
    }

    fn replace_folder(options: &mut DoctorOptions, folder: &DataFolder) {
        for data_folder in &mut options.data_folders {
            if data_folder.role == folder.role {
                *data_folder = folder.clone();
            }
        }
    }
}

#[test]
fn should_write_to_each_data_folder_and_remove_its_probe() {
    let fixture = Fixture::new();

    std::fs::create_dir_all(fixture.path("data/daemon")).expect("the daemon folder");

    let (state, detail, _) = DataFolderReport::check(&fixture, fixture.create_options());
    let entries: Vec<_> = std::fs::read_dir(fixture.path("data/daemon"))
        .expect("lists the daemon folder")
        .collect();

    assert_eq!(
        (state, detail, entries.len()),
        (
            CheckState::Ok,
            format!(
                "Greybel can write to the data folder {}, the toolchain store {}, the daemon folder {} and the worlds \
                 folder {}.",
                fixture.path("data").display(),
                fixture.path("toolchains").display(),
                fixture.path("data/daemon").display(),
                fixture.path("data/worlds").display()
            ),
            0
        )
    );
}

#[test]
fn should_name_the_environment_variable_that_set_a_folder() {
    let fixture = Fixture::new();
    let mut options = fixture.create_options();

    DataFolderReport::replace_folder(
        &mut options,
        &DataFolder {
            role: DataFolderRole::Worlds,
            path: fixture.path("worlds"),
            source: DataFolderSource::Variable,
        },
    );

    let (state, detail, _) = DataFolderReport::check(&fixture, options);

    assert_eq!(state, CheckState::Ok);
    assert!(
        detail.ends_with(&format!(
            "the worlds folder {} (GREYBEL_WORLDS).",
            fixture.path("worlds").display()
        )),
        "{detail}"
    );
}

#[test]
fn should_check_a_missing_folder_through_its_parent_without_creating_it() {
    let fixture = Fixture::new();
    let mut options = fixture.create_options();

    DataFolderReport::replace_folder(
        &mut options,
        &DataFolder {
            role: DataFolderRole::Worlds,
            path: fixture.path("missing/worlds"),
            source: DataFolderSource::Variable,
        },
    );

    let (state, ..) = DataFolderReport::check(&fixture, options);

    assert_eq!(
        (state, fixture.path("missing").exists()),
        (CheckState::Ok, false)
    );
}

#[test]
fn should_warn_when_a_volume_has_little_space() {
    let fixture = Fixture::new();
    let options = DoctorOptions {
        minimum_available_bytes: u64::MAX,
        ..fixture.create_options()
    };
    let (state, detail, manual) = DataFolderReport::check(&fixture, options);

    assert_eq!(state, CheckState::Warning);
    assert!(
        detail.starts_with("Only ") && detail.contains(" MB are free on the volume of the "),
        "{detail}"
    );
    assert!(manual.is_some_and(|manual| manual.starts_with("Free space on the volume of ")));
}

#[cfg(unix)]
mod permissions {
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use super::*;

    struct ReadOnlyFolder<'a>(&'a Path);

    impl<'a> ReadOnlyFolder<'a> {
        fn new(path: &'a Path) -> Self {
            std::fs::create_dir_all(path).expect("creates the folder");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o555))
                .expect("makes the folder read-only");

            Self(path)
        }
    }

    impl Drop for ReadOnlyFolder<'_> {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
        }
    }

    #[test]
    fn should_report_a_folder_that_isnt_writable_with_a_manual_step() {
        let fixture = Fixture::new();
        let folder = fixture.path("toolchains");
        let _read_only = ReadOnlyFolder::new(&folder);
        let (state, detail, manual) = DataFolderReport::check(&fixture, fixture.create_options());

        assert_eq!(
            (state, detail, manual),
            (
                CheckState::Problem,
                format!(
                    "The toolchain store {} isn't writable: Permission denied (os error 13).",
                    folder.display()
                ),
                Some(format!(
                    "Make {} writable for your user, or set GREYBEL_TOOLCHAINS to another folder.",
                    folder.display()
                ))
            )
        );
    }

    #[test]
    fn should_name_the_option_that_chose_a_folder_and_suggest_another() {
        let fixture = Fixture::new();
        let folder = fixture.path("flag-worlds");
        let _read_only = ReadOnlyFolder::new(&folder);
        let mut options = fixture.create_options();

        options.select_flag_folder(DataFolderRole::Worlds, &folder, "--worlds");

        let (state, detail, manual) = DataFolderReport::check(&fixture, options);

        assert_eq!(
            (state, detail, manual),
            (
                CheckState::Problem,
                format!(
                    "The worlds folder {} (--worlds) isn't writable: Permission denied (os error 13).",
                    folder.display()
                ),
                Some(format!(
                    "Make {} writable for your user, or pass another folder to --worlds.",
                    folder.display()
                ))
            )
        );
    }

    #[test]
    fn should_report_a_missing_folder_that_cant_be_created() {
        let fixture = Fixture::new();
        let parent = fixture.path("data");
        let _read_only = ReadOnlyFolder::new(&parent);
        let (state, detail, _) = DataFolderReport::check(&fixture, fixture.create_options());

        assert_eq!(state, CheckState::Problem);
        assert!(
            detail.contains(&format!(
                "The daemon folder {} doesn't exist and can't be created in {}: ",
                fixture.path("data/daemon").display(),
                parent.display()
            )),
            "{detail}"
        );
    }

    #[test]
    fn should_skip_the_data_folder_when_every_folder_is_elsewhere() {
        let fixture = Fixture::new();
        let data = fixture.path("data");
        let _read_only = ReadOnlyFolder::new(&data);
        let mut options = fixture.create_options();

        for (role, path) in [
            (DataFolderRole::Daemon, "daemon"),
            (DataFolderRole::Worlds, "worlds"),
        ] {
            DataFolderReport::replace_folder(
                &mut options,
                &DataFolder {
                    role,
                    path: fixture.path(path),
                    source: DataFolderSource::Variable,
                },
            );
        }

        let (state, detail, _) = DataFolderReport::check(&fixture, options);

        assert_eq!(state, CheckState::Ok, "{detail}");
        assert!(!detail.contains("the data folder"), "{detail}");
    }
}
