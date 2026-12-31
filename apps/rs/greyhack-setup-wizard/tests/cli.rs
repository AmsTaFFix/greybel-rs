use crate::support::FakeGame;

#[test]
fn should_install_bepinex_from_a_zip_without_a_version() {
    let game = FakeGame::new();
    let zip = game.path().join("BepInEx.zip");
    let output = game.run_setup(&["bepinex", "install", "--zip", &zip.to_string_lossy()]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout.starts_with(r#"{"progress":{"message":""#)
            && stdout.contains(r#"{"error":{"message":""#)
            && stdout.contains("BepInEx.zip"),
        "{stdout}"
    );
}

#[test]
fn should_refuse_a_version_together_with_a_zip() {
    let game = FakeGame::new();
    let output = game.run_setup(&[
        "bepinex",
        "install",
        "--bepinex",
        "5",
        "--zip",
        "BepInEx.zip",
    ]);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot be used with"),
        "{output:?}"
    );
}
