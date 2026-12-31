use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{BlockCause, ProgramBlock, System};

const SIGTERM: i32 = 15;
const ENOENT: i32 = 2;
const EACCES: i32 = 13;

fn create_block(cause: BlockCause, has_download_mark: bool) -> ProgramBlock {
    ProgramBlock {
        program: PathBuf::from("/opt/greybel/greybel-daemon"),
        cause,
        has_download_mark,
        detail: "os error 225".to_owned(),
    }
}

fn refuse_mark_read() -> bool {
    panic!("the download mark is read only for a matching failure")
}

#[test]
fn should_map_windows_codes_to_their_cause() {
    for (code, cause) in [
        (225, BlockCause::Antivirus),
        (226, BlockCause::Antivirus),
        (4551, BlockCause::IntegrityPolicy),
        (1260, BlockCause::Policy),
    ] {
        for has_download_mark in [false, true] {
            assert_eq!(
                ProgramBlock::classify_spawn_error(System::Windows, Some(code), || {
                    has_download_mark
                }),
                Some((cause, has_download_mark)),
                "code {code}"
            );
        }
    }
}

#[test]
fn should_ignore_other_windows_codes() {
    for code in [2, 5, 193, 216] {
        assert_eq!(
            ProgramBlock::classify_spawn_error(System::Windows, Some(code), || true),
            None,
            "code {code}"
        );
    }

    assert_eq!(
        ProgramBlock::classify_spawn_error(System::Windows, None, refuse_mark_read),
        None
    );
}

#[test]
fn should_ignore_windows_codes_on_other_systems() {
    for system in [System::MacOs, System::Other] {
        for code in [225, 226, 1260, 4551] {
            assert_eq!(
                ProgramBlock::classify_spawn_error(system, Some(code), || true),
                None
            );
        }
    }
}

#[test]
fn should_blame_gatekeeper_for_a_refused_start_of_a_downloaded_program() {
    assert_eq!(
        ProgramBlock::classify_spawn_error(System::MacOs, Some(ProgramBlock::EPERM), || true),
        Some((BlockCause::Gatekeeper, true))
    );
    assert_eq!(
        ProgramBlock::classify_spawn_error(System::MacOs, Some(ProgramBlock::EPERM), || false),
        None
    );
    assert_eq!(
        ProgramBlock::classify_spawn_error(System::MacOs, Some(ENOENT), refuse_mark_read),
        None
    );
    assert_eq!(
        ProgramBlock::classify_spawn_error(System::MacOs, Some(EACCES), refuse_mark_read),
        None
    );
}

#[test]
fn should_blame_gatekeeper_for_an_early_sigkill_of_a_downloaded_program() {
    let early = Duration::from_millis(2_500);

    assert_eq!(
        ProgramBlock::classify_exit(System::MacOs, Some(ProgramBlock::SIGKILL), early, || true),
        Some(BlockCause::Gatekeeper)
    );
    assert_eq!(
        ProgramBlock::classify_exit(System::MacOs, Some(ProgramBlock::SIGKILL), early, || false),
        None
    );
}

#[test]
fn should_ignore_other_ends() {
    let early = Duration::from_millis(500);
    let late = ProgramBlock::GATEKEEPER_WINDOW + Duration::from_secs(1);

    assert_eq!(
        ProgramBlock::classify_exit(
            System::MacOs,
            Some(ProgramBlock::SIGKILL),
            late,
            refuse_mark_read
        ),
        None
    );
    assert_eq!(
        ProgramBlock::classify_exit(System::MacOs, Some(SIGTERM), early, refuse_mark_read),
        None
    );
    assert_eq!(
        ProgramBlock::classify_exit(System::MacOs, None, early, refuse_mark_read),
        None
    );
    assert_eq!(
        ProgramBlock::classify_exit(
            System::Other,
            Some(ProgramBlock::SIGKILL),
            early,
            refuse_mark_read
        ),
        None
    );
}

#[test]
fn should_blame_gatekeeper_for_an_unresponsive_downloaded_program_on_macos_only() {
    assert_eq!(
        ProgramBlock::classify_unresponsiveness(System::MacOs, || true),
        Some(BlockCause::Gatekeeper)
    );
    assert_eq!(
        ProgramBlock::classify_unresponsiveness(System::MacOs, || false),
        None
    );
    assert_eq!(
        ProgramBlock::classify_unresponsiveness(System::Windows, refuse_mark_read),
        None
    );
}

#[test]
fn should_explain_gatekeeper_with_the_settings_and_the_command() {
    let message = create_block(BlockCause::Gatekeeper, true).to_string();

    assert_eq!(
        message,
        "macOS blocked greybel-daemon because it was downloaded from the internet and isn't notarized. Allow it under \
         System Settings › Privacy & Security, or remove the download mark: xattr -dr com.apple.quarantine \
         \"/opt/greybel\" (os error 225)"
    );
}

#[test]
fn should_explain_defender_with_protection_history_and_submission() {
    let message = create_block(BlockCause::Antivirus, false).to_string();

    assert!(
        message
            .starts_with("Microsoft Defender or another antivirus program blocked greybel-daemon.")
    );
    assert!(message.contains("Protection history"));
    assert!(message.contains("https://www.microsoft.com/wdsi/filesubmission"));
    assert!(!message.contains("Unblock-File"));
    assert!(message.ends_with(" (os error 225)"));
}

#[test]
fn should_explain_policies() {
    let integrity = create_block(BlockCause::IntegrityPolicy, false).to_string();
    let policy = create_block(BlockCause::Policy, false).to_string();

    assert!(
        integrity.starts_with("Smart App Control or an App Control policy blocked greybel-daemon")
    );
    assert!(integrity.contains("App & browser control"));
    assert!(policy.starts_with(
        "A Windows policy (AppLocker or a software restriction policy) blocked greybel-daemon."
    ));
    assert!(policy.contains("\"/opt/greybel\""));
}

#[test]
fn should_add_unblock_file_for_a_windows_program_with_the_download_mark() {
    for cause in [
        BlockCause::Antivirus,
        BlockCause::IntegrityPolicy,
        BlockCause::Policy,
    ] {
        let message = create_block(cause, true).to_string();

        assert!(
            message.contains(
                ". The files carry the download mark; remove it in PowerShell: Get-ChildItem \"/opt/greybel\" | \
                 Unblock-File (os error 225)"
            ),
            "{message}"
        );
    }
}

#[test]
fn should_name_antivirus_software_for_a_missing_program_on_windows_only() {
    assert!(
        ProgramBlock::find_absence_hint(System::Windows)
            .contains("Microsoft Defender may have removed it")
    );
    assert_eq!(ProgramBlock::find_absence_hint(System::MacOs), "");
    assert_eq!(ProgramBlock::find_absence_hint(System::Other), "");
}

#[test]
fn should_describe_a_missing_program_with_the_original_error() {
    let program = Path::new("/nonexistent/greybel-daemon");
    let error = std::io::Error::from(std::io::ErrorKind::NotFound);
    let message = ProgramBlock::describe_spawn_error(program, &error);

    assert_eq!(message, format!("{error}{}", ProgramBlock::absence_hint()));
}

#[test]
fn should_keep_other_spawn_errors() {
    let program = Path::new("/nonexistent/greybel-daemon");
    let error = std::io::Error::from(std::io::ErrorKind::OutOfMemory);

    assert_eq!(
        ProgramBlock::describe_spawn_error(program, &error),
        error.to_string()
    );
}

#[test]
fn should_name_the_command_that_removes_the_download_mark() {
    assert_eq!(
        ProgramBlock::create_unblock_command(System::MacOs, "/opt/greybel").as_deref(),
        Some("xattr -dr com.apple.quarantine \"/opt/greybel\"")
    );
    assert_eq!(
        ProgramBlock::create_unblock_command(System::Windows, "C:\\greybel").as_deref(),
        Some("Get-ChildItem \"C:\\greybel\" | Unblock-File")
    );
    assert_eq!(
        ProgramBlock::create_unblock_command(System::Other, "/opt/greybel"),
        None
    );
}
