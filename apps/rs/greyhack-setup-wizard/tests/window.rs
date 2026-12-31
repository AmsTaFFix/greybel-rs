use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::support::FakeGame;

#[test]
fn should_list_bepinex_5_and_the_hook_for_a_game_without_them() {
    let game = FakeGame::new();
    let mut window = game.window();

    window.run();
    window.get_by_label("Not ready: BepInEx isn't installed.");
    window.get_by_label("Apply...").click();
    window.run();

    window.get_by_label_contains("Download BepInEx 5.4.23.6 from https://github.com/BepInEx/");
    window.get_by_label_contains("Download the message hook of greyhack-message-hook/v");
    window.get_by_label("Cancel").click();
    window.run();

    assert!(window.query_by_label("Apply these changes?").is_none());
}

#[test]
fn should_have_nothing_to_change_once_set_up() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("BepInEx/plugins/GreyHackMessageHook5.dll");

    let mut window = game.window();

    window.run();
    window.get_by_label(
        "Setup is done. The message hook installed in the game listens on port 7777.",
    );
    window.get_by_label("Nothing to change.");

    assert!(
        window
            .get_by_label("Apply...")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn should_remove_the_hook_after_the_review() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("BepInEx/plugins/GreyHackMessageHook5.dll");

    let mut window = game.window();

    window.run();
    window.get_by_label("Remove the message hook").click();
    window.run();
    window.get_by_label("Apply...").click();
    window.run();
    window.get_by_role_and_label(Role::Label, "Remove the message hook");
    window.get_by_label("Apply").click();

    let deadline = Instant::now() + Duration::from_secs(10);

    while window.query_by_label("Setup complete.").is_none() {
        assert!(Instant::now() < deadline, "the setup finishes");
        std::thread::sleep(Duration::from_millis(20));
        window.step();
    }

    window.get_by_label("Not ready: the message hook isn't installed.");

    assert!(
        !game
            .path()
            .join("BepInEx/plugins/GreyHackMessageHook5.dll")
            .exists()
    );
}

#[test]
fn should_reject_a_port_outside_1_to_65535() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("BepInEx/plugins/GreyHackMessageHook5.dll");

    let mut window = game.window();

    window.run();

    let port = window.get_by_role_and_label(Role::TextInput, "Port");

    port.focus();
    port.type_text("0");
    window.run();

    window.get_by_label("Enter a port: a whole number from 1 to 65535.");
}

#[test]
fn should_show_the_launch_option_and_the_duplicate_steam_library() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("libsteam_api.dylib");

    let mut window = game.window();

    window.run();
    window.get_by_label_contains("run_bepinex.sh\" %command%");
    window.get_by_label("Remove the duplicate libsteam_api.dylib");
    window.get_by_label_contains("libsteam_api.dylib crashes Grey Hack under BepInEx");
}

#[test]
fn should_list_the_greybel_fixes_in_the_review() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("BepInEx/plugins/GreyHackMessageHook5.dll");

    let mut window = game.window_with_greybel("0.9.0");

    wait_for_label(
        &mut window,
        "Daemon version: The daemon is greybel 0.9.0, older than 1.0.0.",
    );
    window.get_by_label_contains("Toolchain: greybel 1.0.0 isn't installed in ");
    window
        .get_by_label("Install greybel 1.0.0 in the toolchain store")
        .click();
    window.run();
    window.get_by_label("Apply...").click();
    window.run();
    window.get_by_role_and_label(
        Role::Label,
        "Replace the daemon with the daemon of greybel 1.0.0",
    );

    assert!(
        window
            .query_by_role_and_label(Role::Label, "Install greybel 1.0.0 in the toolchain store")
            .is_none()
    );

    window.get_by_label("Apply").click();
    wait_for_label(&mut window, "Setup complete.");
    wait_for_label(
        &mut window,
        "Daemon version: The daemon is greybel 1.0.0, as this Greybel.",
    );
}

#[test]
fn should_enable_the_terminal_extension_after_the_review() {
    let game = FakeGame::new();

    game.write("BepInEx/core/BepInEx.dll")
        .write("BepInEx/plugins/GreyHackMessageHook5.dll");
    std::fs::create_dir_all(game.path().join("BepInEx/config")).expect("the settings folder");
    std::fs::write(
        game.path().join("BepInEx/config/GreyHackMessageHook.cfg"),
        "[General]\n\nFeatures = \n",
    )
    .expect("the settings");

    let mut window = game.window();

    window.run();
    window.get_by_label("Terminal extension").click();
    window.run();
    window.get_by_label("Apply...").click();
    window.run();
    window.get_by_role_and_label(
        Role::Label,
        "Set the message hook's features to terminal-extension",
    );
    window.get_by_label("Apply").click();
    wait_for_label(&mut window, "Setup complete.");

    assert!(
        std::fs::read_to_string(game.path().join("BepInEx/config/GreyHackMessageHook.cfg"))
            .expect("the settings")
            .contains("Features = terminal-extension\n")
    );
}

fn wait_for_label(
    window: &mut egui_kittest::Harness<'static, greyhack_setup_wizard::window::SetupWindow>,
    label: &str,
) {
    let deadline = Instant::now() + Duration::from_secs(10);

    while window.query_by_label(label).is_none() {
        assert!(Instant::now() < deadline, "the window shows {label}");
        std::thread::sleep(Duration::from_millis(20));
        window.step();
    }
}
