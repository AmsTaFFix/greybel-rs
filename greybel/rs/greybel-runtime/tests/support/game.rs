use std::path::Path;
use std::time::Duration;

use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::Game;
use greybel_test_support::local::run_local;
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::editor::{SourceBreakpoint, Variable, Variables};
use super::runtime::create_breakpoints_request;
use super::{Harness, MAIN};

pub fn run_game_capture_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) =
            Game::start_with_display_and_player(folder, GameDisplay::Offscreen).await;

        client.shutdown().await;
        test(game.test_port()).await;
    });
}

pub fn run_game_feature_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    features: &[&str],
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) = Game::start_process_with_display_and_player_and_features(
            folder,
            GameDisplay::Offscreen,
            features,
        )
        .await;

        client.shutdown().await;
        test(game.test_port()).await;
    });
}

pub fn run_game_program_feature_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    features: &[&str],
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) = Game::start_process_with_display_and_player_and_features(
            folder,
            GameDisplay::Offscreen,
            features,
        )
        .await;

        client.shutdown().await;
        test(game.port()).await;
    });
}

pub fn run_game_image_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) =
            Game::start_with_display_and_player(folder, GameDisplay::Offscreen).await;

        client.shutdown().await;
        test(game.port()).await;
    });
}

/// Every frame of the game takes `frame`, as on macOS while its window is behind other windows.
pub fn run_game_frame_interval_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    frame: Duration,
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) =
            Game::start_with_display_and_player(folder, GameDisplay::Offscreen).await;

        let test_client = TestClient::connect(TestClientOptions::with_port(game.test_port()))
            .await
            .expect("the test-support client connects");

        test_client
            .pace_frames(frame)
            .await
            .expect("the game's frames slow down");
        client.shutdown().await;
        test(game.port()).await;
        test_client.shutdown();
    });
}

pub fn run_game_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) = Game::start_with_player(folder).await;

        client.shutdown().await;
        test(game.port()).await;
    });
}

pub async fn set_breakpoints_on_io(harness: &mut Harness, breakpoints: Vec<SourceBreakpoint>) {
    harness
        .request_on_io(&create_breakpoints_request(MAIN, breakpoints))
        .await
        .expect("set");
}

pub async fn request_variables_on_io(harness: &mut Harness, reference: u32) -> Vec<Variable> {
    harness
        .request_on_io(&Variables { reference })
        .await
        .expect("variables")
}
