use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn detect_host_rid(system: &str, machine: &str) -> String {
    let folder = std::env::temp_dir().join(format!(
        "mono-regex-build-script-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));

    std::fs::create_dir_all(&folder).expect("a temporary folder");

    let uname = folder.join("uname");

    std::fs::write(
        &uname,
        format!("#!/bin/sh\ncase \"$1\" in -s) echo '{system}' ;; -m) echo '{machine}' ;; esac\n"),
    )
    .expect("a written uname");
    std::fs::set_permissions(&uname, std::fs::Permissions::from_mode(0o755))
        .expect("an executable uname");

    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dotnet/mono-regex/build.sh");
    let path = format!(
        "{}:{}",
        folder.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let output = Command::new("bash")
        .arg(script)
        .arg("--host-rid")
        .env("PATH", path)
        .output()
        .expect("bash runs");
    let _ = std::fs::remove_dir_all(&folder);

    assert!(
        output.status.success(),
        "build.sh: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[test]
fn should_build_for_arm64_windows_although_git_bash_says_x86_64() {
    assert_eq!(
        detect_host_rid("MSYS_NT-10.0-22621-ARM64", "x86_64"),
        "win-arm64"
    );
}

#[test]
fn should_build_for_the_machine_uname_names() {
    assert_eq!(
        detect_host_rid("MINGW64_NT-10.0-22621", "x86_64"),
        "win-x64"
    );
    assert_eq!(detect_host_rid("Linux", "aarch64"), "linux-arm64");
    assert_eq!(detect_host_rid("Darwin", "arm64"), "osx-arm64");
}
