use std::time::Duration;

use greybel_test_support::game::message_hook::MockMessageHook;
use greybel_test_support::local::run_local;
use greybel_test_support::port::PortProbe;
use greyhack_game_watch::WatchServer;
use greyhack_message_hook_client::protocol::provider::SessionChangeRpc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::bindings::game_watch_client::{GameSession, GameState};
use crate::watcher::Watcher;

fn create_session_change(has_player_client: bool) -> SessionChangeRpc<'static> {
    SessionChangeRpc {
        has_player_client,
        is_single_player: true,
        plugin_version: "1.2.3".into(),
        game_version: "0.9".into(),
    }
}

fn has_player(state: &GameState) -> Option<bool> {
    match state {
        GameState::Session(GameSession { has_player, .. }) => Some(*has_player),
        GameState::Unreachable { .. } => None,
    }
}

#[test]
fn should_send_the_hooks_session_changes_to_every_watching_client() {
    run_local(async {
        let hook = MockMessageHook::with_status("1.2.3", true, None);
        let endpoint = Watcher::start_server(hook.port, Duration::from_secs(30)).await;
        let mut first_watcher = Watcher::connect(&endpoint).await;
        let mut second_watcher = Watcher::connect(&endpoint).await;
        let initial_states = (first_watcher.watch().await, second_watcher.watch().await);

        hook.push(create_session_change(false));

        let changes = (
            first_watcher.receive_change().await,
            second_watcher.receive_change().await,
        );

        assert_eq!(initial_states.0, initial_states.1);
        assert_eq!(has_player(&initial_states.0), Some(true));
        assert_eq!(has_player(&changes.0), Some(false));
        assert_eq!(changes.0, changes.1);
    });
}

#[test]
fn should_report_the_game_unreachable_when_it_closes_the_connection_and_connect_again_on_a_watch() {
    run_local(async {
        let hook = MockMessageHook::with_status("1.2.3", true, None);
        let port = hook.port;
        let endpoint = Watcher::start_server(port, Duration::from_secs(30)).await;
        let mut watcher = Watcher::connect(&endpoint).await;
        let initial_state = watcher.watch().await;

        hook.close();

        let disconnect = watcher.receive_change().await;
        let refusal = watcher.watch().await;
        let refusal_change = watcher.receive_change().await;
        let _new_hook = MockMessageHook::with_status_on_port(port, "1.2.3", true, None);
        let reconnection = watcher.watch().await;
        let reconnection_change = watcher.receive_change().await;

        assert_eq!(has_player(&initial_state), Some(true));
        assert!(
            matches!(&disconnect, GameState::Unreachable { message } if message.contains("closed")),
            "{disconnect:?}"
        );
        assert!(
            matches!(&refusal, GameState::Unreachable { message } if message.contains("doesn't respond")),
            "{refusal:?}"
        );
        assert_eq!(refusal_change, refusal);
        assert_eq!(has_player(&reconnection), Some(true));
        assert_eq!(reconnection_change, reconnection);
    });
}

#[test]
fn should_report_the_game_the_message_hook_runs_in() {
    run_local(async {
        let hook = MockMessageHook::with_status("1.2.3", false, None);
        let endpoint = Watcher::start_server(hook.port, Duration::from_secs(30)).await;
        let watcher = Watcher::connect(&endpoint).await;

        let state = watcher.watch().await;

        let GameState::Session(session) = state else {
            panic!("a session: {state:?}");
        };

        assert_eq!(
            (
                session.hook_version.as_str(),
                session.game_version.as_str(),
                session.has_player,
                session.is_single_player
            ),
            ("1.2.3", "0.9", true, false)
        );
        assert_ne!(session.target_hook_version, "1.2.3");
    });
}

#[test]
fn should_report_the_game_unreachable_while_nothing_listens_on_its_port() {
    run_local(async {
        let port = PortProbe::find();
        let endpoint = Watcher::start_server(port, Duration::from_secs(30)).await;
        let watcher = Watcher::connect(&endpoint).await;

        let state = watcher.watch().await;

        assert!(
            matches!(&state, GameState::Unreachable { message } if message.contains(&port.to_string())),
            "{state:?}"
        );
    });
}

#[test]
fn should_end_after_its_last_client_disconnects() {
    run_local(async {
        let hook = MockMessageHook::with_status("1.2.3", true, None);
        let server = WatchServer::bind(hook.port, Duration::from_millis(200))
            .await
            .expect("a listener");
        let endpoint = server.endpoint().expect("an endpoint");
        let server_task = tokio::task::spawn_local(server.serve(None));
        let watcher = Watcher::connect(&endpoint).await;

        watcher.watch().await;
        tokio::time::sleep(Duration::from_millis(400)).await;

        let is_active_with_client = !server_task.is_finished();

        drop(watcher);

        tokio::time::timeout(Duration::from_secs(5), server_task)
            .await
            .expect("an idle end")
            .expect("a finished server");

        assert!(is_active_with_client);
    });
}

#[test]
fn should_close_the_connection_of_a_client_that_disconnects() {
    run_local(async {
        let hook = MockMessageHook::with_status("1.2.3", true, None);
        let endpoint = Watcher::start_server(hook.port, Duration::from_secs(30)).await;
        let mut stream = TcpStream::connect(&endpoint).await.expect("a connection");

        stream.shutdown().await.expect("the client's end closes");

        let end =
            tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut Vec::new())).await;

        assert!(matches!(end, Ok(Ok(_))), "{end:?}");
    });
}
