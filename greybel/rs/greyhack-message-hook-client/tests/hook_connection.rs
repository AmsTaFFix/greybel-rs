use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::protocol::provider::SessionChangeRpc;
use greyhack_message_hook_client::{ClientError, ClientOptions, HookConnection};

use crate::support::older_hook::OlderHook;

#[tokio::test]
async fn should_ask_to_update_an_incompatible_hook() {
    let port = OlderHook::start().await;

    let failure = HookConnection::open(ClientOptions::with_port(port))
        .await
        .expect_err("a refusal");

    assert!(failure.is_version_refusal(), "{failure:?}");
    assert_eq!(
        failure.to_string(),
        format!(
            "Grey Hack's message hook on port {port} is incompatible with this version of Greybel; \
             `greybel game hook install` updates it."
        )
    );
}

#[tokio::test]
async fn should_receive_the_session_changes_the_hook_sends() {
    let hook = MockMessageHook::with_status("1.2.3", true, None);
    let mut connection = HookConnection::open(ClientOptions::with_port(hook.port))
        .await
        .expect("a connection");

    hook.push(SessionChangeRpc {
        has_player_client: false,
        is_single_player: true,
        plugin_version: "1.2.3".into(),
        game_version: "0.9".into(),
    });

    let mut has_player = connection.status().has_player_client;

    while has_player {
        has_player = connection
            .receive_status()
            .await
            .expect("a status")
            .has_player_client;
    }

    assert!(connection.status().status);
    assert!(connection.status().is_single_player);
}

#[tokio::test]
async fn should_fail_to_receive_a_status_once_the_game_closes_the_connection() {
    let hook = MockMessageHook::with_status("1.2.3", true, None);
    let mut connection = HookConnection::open(ClientOptions::with_port(hook.port))
        .await
        .expect("a connection");

    hook.close();

    let failure = loop {
        if let Err(failure) = connection.receive_status().await {
            break failure;
        }
    };

    assert!(
        matches!(failure.source, ClientError::Disconnect),
        "{failure:?}"
    );
}
