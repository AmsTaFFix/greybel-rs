use std::time::Duration;

use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::Game;
use greybel_test_support::local::run_local;
use greyhack_test_support_client::{TestClient, TestClientOptions};

use crate::bindings::game_watch_client::{GameSession, GameState};
use crate::watcher::Watcher;

/// The game reloads its scene and starts single player again, as the test plugin does at startup.
const SESSION_ENTRY_TIMEOUT: Duration = Duration::from_secs(120);

fn has_player(state: &GameState) -> Option<bool> {
    match state {
        GameState::Session(GameSession { has_player, .. }) => Some(*has_player),
        GameState::Unreachable { .. } => None,
    }
}

#[test]
fn should_send_the_session_changes_of_the_game_and_connect_to_it_again_after_a_restart() {
    run_local(async {
        let folder = env!("CARGO_TARGET_TMPDIR");
        let (game, client) =
            Game::start_own_with_player(folder, "game-watch", GameDisplay::Offscreen, 0).await;
        let port = game.port();

        client.shutdown().await;

        let endpoint = Watcher::start_server(port, Duration::from_secs(30)).await;
        let mut watcher = Watcher::connect(&endpoint).await;
        let session_entry = watcher.watch().await;
        let test_client = TestClient::connect(TestClientOptions {
            request_timeout: Duration::from_secs(120),
            ..TestClientOptions::with_port(game.test_port())
        })
        .await
        .expect("the test-support protocol connects");

        test_client
            .disconnect_player()
            .await
            .expect("the player returns to the BIOS");

        let bios_return = watcher.receive_change_within(SESSION_ENTRY_TIMEOUT).await;
        let second_session_entry = watcher.receive_change_within(SESSION_ENTRY_TIMEOUT).await;

        test_client.shutdown();
        drop(game);

        let disconnect = watcher.receive_change().await;
        let (second_game, client) =
            Game::start_own_with_player(folder, "game-watch", GameDisplay::Offscreen, port).await;

        client.shutdown().await;

        let reconnection = watcher.watch().await;

        drop(second_game);

        assert_eq!(has_player(&session_entry), Some(true));
        assert_eq!(has_player(&bios_return), Some(false));
        assert_eq!(has_player(&second_session_entry), Some(true));
        assert!(
            matches!(&disconnect, GameState::Unreachable { message } if message.contains("closed")),
            "{disconnect:?}"
        );
        assert_eq!(has_player(&reconnection), Some(true));
    });
}
