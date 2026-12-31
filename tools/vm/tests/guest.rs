use std::path::Path;
use std::process::Command;

/// Returns file descriptor 3 because common.sh redirects standard output to the request's log.
fn run_linux_common(request: &serde_json::Value, script: &str) -> String {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut request = request.clone();

    request["log"] = folder.path().join("run.log").to_string_lossy().into();

    let request_path = folder.path().join("request.json");

    std::fs::write(&request_path, request.to_string()).expect("a written request");

    let common = Path::new(env!("CARGO_MANIFEST_DIR")).join("guest/linux/common.sh");

    let output = Command::new("bash")
        .arg("-c")
        .arg(format!("exec 3>&1; source \"$0\" \"$1\"; {script}"))
        .arg(&common)
        .arg(&request_path)
        .output()
        .expect("bash runs");

    assert!(
        output.status.success(),
        "bash: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn should_read_every_cargo_tool_of_a_linux_request() {
    let request = serde_json::json!({
        "toolchain": { "cargo": { "reman-cli": "1.2.0", "typeport-cli": "0.5.0" } },
    });

    // provision.sh's loop over the crates it installs.
    let crates = run_linux_common(
        &request,
        "while IFS= read -r -d '' crate; do echo \"$crate\" >&3; done < <(read_request_cargo_tools)",
    );

    assert_eq!(crates, "reman-cli@1.2.0\ntypeport-cli@0.5.0\n");
}
