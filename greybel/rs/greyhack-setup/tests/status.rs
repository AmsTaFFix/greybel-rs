use greyhack_setup::hook::MessageHook;
use greyhack_setup::{
    BepInExSource, Downloader, Feature, GameStatus, HookSource, Platform, Readiness, Setup,
    SetupEvent,
};

use crate::support::TemporaryFolder;

#[test]
fn should_be_ready_once_bepinex_the_hook_and_the_port_are_set_up() {
    let folder = TemporaryFolder::new();
    let cache = TemporaryFolder::new();
    let downloader = Downloader::new(cache.path().to_path_buf());
    let setup = Setup::new(folder.create_game(), Platform::MacOS, &downloader);
    let archive = folder.create_archive(
        "stable.zip",
        &[("run_bepinex.sh", ""), ("BepInEx/core/BepInEx.dll", "")],
    );
    let hook = folder.write("build/GreyHackMessageHook5.dll", "");
    let mut messages = Vec::new();
    let mut progress = |message: String| messages.push(message);

    assert_eq!(setup.status().readiness, Readiness::NoBepInEx);

    setup
        .install_bepinex(&BepInExSource::Archive(archive), &mut progress)
        .expect("BepInEx");

    assert_eq!(setup.status().readiness, Readiness::NoHook);

    setup
        .install_hook(None, &HookSource::Assembly(hook), &mut progress)
        .expect("the hook");
    setup.configure_port(7797, &mut progress).expect("the port");

    let status = setup.status();

    assert_eq!(status.readiness, Readiness::Ready { port: 7797 });
    assert_eq!(status.hook.as_deref(), Some("GreyHackMessageHook5"));

    let script_option = format!("\"{}\" %command%", folder.join("run_bepinex.sh").display());
    let launch_option = if cfg!(target_arch = "aarch64") {
        format!("/usr/bin/arch -arm64 /bin/sh {script_option}")
    } else {
        script_option
    };

    assert_eq!(status.launch_option, Some(launch_option));
    assert_eq!(messages.len(), 4);
}

#[test]
fn should_report_feature_status() {
    let folder = TemporaryFolder::new();
    let cache = TemporaryFolder::new();
    let downloader = Downloader::new(cache.path().to_path_buf());
    let setup = Setup::new(folder.create_game(), Platform::Linux, &downloader);

    assert_eq!(setup.status().features, MessageHook::DEFAULT_FEATURES);
    setup.configure_features(&[], &mut |_| {}).expect("none");
    assert_eq!(setup.status().features, []);
    setup
        .configure_features(&[Feature::TerminalExtension], &mut |_| {})
        .expect("terminal extension");
    assert_eq!(setup.status().features, [Feature::TerminalExtension]);
}

#[test]
fn should_start_an_intel_only_bepinex_from_steam_without_a_processor_choice() {
    let folder = TemporaryFolder::new();
    let cache = TemporaryFolder::new();
    let downloader = Downloader::new(cache.path().to_path_buf());
    let setup = Setup::new(folder.create_game(), Platform::MacOS, &downloader);
    let archive = folder.create_archive(
        "beta.zip",
        &[
            ("run_bepinex.sh", "archpreference=\"\"\n"),
            ("BepInEx/core/BepInEx.Unity.Mono.dll", ""),
            ("BepInEx/core/BepInEx.Core.dll", ""),
        ],
    );
    let mut progress = |_: String| {};

    setup
        .install_bepinex(&BepInExSource::Archive(archive), &mut progress)
        .expect("BepInEx");

    assert_eq!(
        setup.status().launch_option,
        Some(format!(
            "\"{}\" %command%",
            folder.join("run_bepinex.sh").display()
        ))
    );
}

#[test]
fn should_report_a_hook_of_another_version_as_connecting() {
    let folder = TemporaryFolder::new();
    let game = folder.create_game();

    folder.write("BepInEx/core/BepInEx.dll", "");
    folder.copy_fixture("hook-1.2.6.dll", "BepInEx/plugins/GreyHackMessageHook5.dll");

    let status = GameStatus::read(&game, Platform::Windows);

    assert_eq!(status.hook_version.as_deref(), Some("1.2.6"));
    assert_eq!(
        status.readiness,
        Readiness::OtherHookVersion {
            version: "1.2.6".to_owned(),
            target_version: MessageHook::VERSION.to_owned(),
            port: 7777
        }
    );
    assert_eq!(
        status.readiness_text(),
        format!(
            "The message hook installed in the game listens on port 7777, but it is version 1.2.6 and this Greybel uses {}. Install the message hook again to update it.",
            MessageHook::VERSION
        )
    );
}

#[test]
fn should_be_ready_with_a_hook_without_a_version() {
    let folder = TemporaryFolder::new();
    let game = folder.create_game();

    folder.write("BepInEx/core/BepInEx.dll", "");
    folder.write("BepInEx/plugins/GreyHackMessageHook5.dll", "");

    let status = GameStatus::read(&game, Platform::Windows);

    assert_eq!(status.hook_version, None);
    assert_eq!(status.readiness, Readiness::Ready { port: 7777 });
}

#[test]
fn should_name_the_hook_build_bepinex_needs() {
    let folder = TemporaryFolder::new();
    let game = folder.create_game();

    folder.write("BepInEx/core/BepInEx.Unity.Mono.dll", "");
    folder.write("BepInEx/plugins/GreyHackMessageHook5.dll", "");

    let status = GameStatus::read(&game, Platform::Windows);

    assert_eq!(
        status.readiness_text(),
        "Not ready: GreyHackMessageHook5 is the message hook for another BepInEx version. BepInEx 6 needs GreyHackMessageHook."
    );
    assert_eq!(status.launch_option, None);
}

#[test]
fn should_find_the_duplicate_steam_library_that_crashes_bepinex_on_macos() {
    let folder = TemporaryFolder::new();
    let cache = TemporaryFolder::new();
    let downloader = Downloader::new(cache.path().to_path_buf());

    folder.write("BepInEx/core/BepInEx.dll", "");
    folder.write("libsteam_api.dylib", "");

    let setup = Setup::new(folder.create_game(), Platform::MacOS, &downloader);

    assert_eq!(
        setup.status().duplicate_steam_api,
        Some(folder.join("libsteam_api.dylib").display().to_string())
    );

    setup
        .remove_duplicate_steam_api(&mut |_| {})
        .expect("removed");

    assert_eq!(setup.status().duplicate_steam_api, None);
}

#[test]
fn should_reject_a_port_outside_1_to_65535() {
    let folder = TemporaryFolder::new();
    let cache = TemporaryFolder::new();
    let downloader = Downloader::new(cache.path().to_path_buf());
    let setup = Setup::new(folder.create_game(), Platform::Linux, &downloader);

    let error = setup
        .configure_port(70_000, &mut |_| {})
        .expect_err("too large");

    assert_eq!(
        error.to_string(),
        "70000 isn't a valid port. Use a number from 1 to 65535."
    );
    assert_eq!(setup.status().port, None);
    assert_eq!(MessageHook::DEFAULT_PORT, 7777);
}

#[test]
fn should_write_each_status_line_as_the_schema_declares_it() {
    let folder = TemporaryFolder::new();
    let game = folder.create_game();

    folder.write("BepInEx/core/BepInEx.dll", "");

    let status = GameStatus::read(&game, Platform::Windows);
    let line = SetupEvent::Status(status.create_report(Platform::Windows)).to_line();
    let json: serde_json::Value = serde_json::from_str(&line).expect("JSON");
    let report = &json["status"];

    assert_eq!(report["status"]["bepinex"]["major"], "Stable");
    assert_eq!(
        report["status"]["readiness"],
        serde_json::json!({ "NoHook": {} })
    );
    assert_eq!(
        report["status"]["duplicateSteamApi"],
        serde_json::Value::Null
    );
    assert_eq!(report["readinessText"], status.readiness_text());
    assert_eq!(report["bepinexReleases"][1]["major"], "Beta");
    assert_eq!(
        SetupEvent::Progress {
            message: "Removed a".to_owned()
        }
        .to_line(),
        r#"{"progress":{"message":"Removed a"}}"#
    );
}
