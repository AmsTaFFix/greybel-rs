use std::path::{Path, PathBuf};

use greybel_daemon_server::{BlockCause, ProgramBlock};
use greybel_test_support::TempFolder;

use crate::support::daemon::TestDaemon;

/// `ERROR_VIRUS_INFECTED`
const VIRUS: i32 = 225;

fn copy_example(folder: &TempFolder, name: &str) -> PathBuf {
    let program = folder.path().join(format!("{name}.exe"));

    std::fs::copy(
        TestDaemon::examples_folder().join("task-reporter.exe"),
        &program,
    )
    .expect("copies the example");

    program
}

fn mark(program: &Path) {
    let mut stream = program.as_os_str().to_owned();

    stream.push(":Zone.Identifier");
    std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").expect("writes the stream");
}

#[test]
fn should_add_unblock_file_for_a_blocked_program_with_the_download_mark() {
    let folder = TempFolder::new("greybel-download-mark", std::iter::empty::<(&str, &str)>());
    let program = copy_example(&folder, "greybel-daemon");
    let error = std::io::Error::from_raw_os_error(VIRUS);
    let plain_block =
        ProgramBlock::from_spawn_error(&program, &error).expect("Defender blocked it");

    mark(&program);

    let mark_block = ProgramBlock::from_spawn_error(&program, &error).expect("Defender blocked it");

    assert_eq!(
        (plain_block.cause(), mark_block.cause()),
        (BlockCause::Antivirus, BlockCause::Antivirus)
    );
    assert!(!plain_block.to_string().contains("Unblock-File"));
    assert!(
        mark_block.to_string().contains(&format!(
            "Get-ChildItem \"{}\" | Unblock-File",
            folder.path().display()
        )),
        "{mark_block}"
    );
}

#[test]
fn should_start_a_program_with_the_download_mark() {
    let folder = TempFolder::new(
        "greybel-download-mark-start",
        std::iter::empty::<(&str, &str)>(),
    );
    let program = copy_example(&folder, "greybel-runtime");

    mark(&program);

    let mut child = std::process::Command::new(&program)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("CreateProcess starts a program with the download mark");

    let _ = child.kill();
    let _ = child.wait();
}
