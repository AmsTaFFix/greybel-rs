use std::sync::Arc;
use std::time::Duration;

use greyhack_message_hook_client::ClientError;
use greyhack_message_hook_client::protocol::provider::{
    CreateContextRpc, DeploySessionRpc, DisposeContextRpc, DisposeDeploySessionRpc,
};
use serde_json::Value;

use crate::support::host::{Host, extract_values, handle_game_status, is};
use crate::support::{
    CONTEXT_STEP_EVENTS, PID, create_context_options, create_context_replies,
    create_deploy_replies, receive_messages, run_line,
};

#[tokio::test]
async fn should_return_the_status_the_game_sends_on_a_health_check() {
    let (_host, client, _rx) =
        Host::connect(env!("CARGO_TARGET_TMPDIR"), Arc::new(handle_game_status)).await;

    let status = client.health_check().await.unwrap();

    client.shutdown().await;

    assert_eq!(status.plugin_version, "1.2.3");
    assert!(status.has_player_client);
}

#[tokio::test]
async fn should_relay_a_deploy_session_through_the_proxy() {
    let (_host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_deploy_replies::<Value, Value>),
    )
    .await;
    let deployment = client.start_deployment("script", &[], None).await.unwrap();
    let mut progress = Vec::new();
    let end = deployment
        .run(
            Duration::from_secs(5),
            |prompt| {
                Ok::<_, ()>(if prompt == "ready" {
                    "go".to_owned()
                } else {
                    String::new()
                })
            },
            |line| progress.push(line.to_owned()),
        )
        .await
        .unwrap();

    client.shutdown().await;

    assert_eq!(progress, ["started", "ran go"]);
    assert_eq!(end.map(|end| end.output), Ok("done".to_owned()));
}

#[tokio::test]
async fn should_dispose_the_deploy_sessions_of_a_closed_connection() {
    let (_host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_deploy_replies::<Value, Value>),
    )
    .await;
    let deployment = client.start_deployment("script", &[], None).await.unwrap();
    let id = deployment.id().to_owned();

    client.shutdown().await;

    let disposal = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let message = rx.recv().await.expect("the proxy disposes the session");

            if is::<DisposeDeploySessionRpc>(&message) {
                return message;
            }
        }
    })
    .await
    .expect("the proxy disposes the session in time");

    assert_eq!(
        extract_values::<DisposeDeploySessionRpc>(&disposal)["session_id"],
        id.as_str()
    );
}

#[tokio::test]
async fn should_dispose_the_contexts_a_closed_connection_left() {
    let (_host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;
    let first_context = client
        .create_context(create_context_options())
        .await
        .unwrap();
    let second_context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    first_context.dispose().await.unwrap();
    client.shutdown().await;

    let mut disposals = Vec::new();

    let _ = tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(message) = rx.recv().await {
            if is::<DisposeContextRpc>(&message) {
                disposals.push(
                    extract_values::<DisposeContextRpc>(&message)["context_id"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
            }
        }
    })
    .await;

    assert_eq!(disposals, [first_context.id(), second_context.id()]);
}

#[tokio::test]
async fn should_keep_the_contexts_of_another_connection_when_one_closes() {
    let (host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;
    let other_client = host.connect_client().await;
    let other = other_client
        .create_context(create_context_options())
        .await
        .unwrap();

    client.shutdown().await;

    let disposal = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let message = rx.recv().await?;

            if is::<DisposeContextRpc>(&message) {
                return Some(message);
            }
        }
    })
    .await;

    other_client.shutdown().await;

    assert!(
        !matches!(disposal, Ok(Some(_))),
        "{} was disposed: {disposal:?}",
        other.id()
    );
}

#[tokio::test]
async fn should_end_the_wait_for_a_deploy_session_when_the_game_closes_the_connection() {
    let (host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(|message: &Value| {
            if is::<DeploySessionRpc>(message) {
                Vec::new()
            } else {
                create_deploy_replies::<Value, Value>(message)
            }
        }),
    )
    .await;
    let deployment = client.start_deployment("script", &[], None).await.unwrap();
    let wait = tokio::spawn(async move {
        deployment
            .run(
                Duration::from_secs(60),
                |_| Ok::<_, ()>(String::new()),
                |_| {},
            )
            .await
    });

    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(host);

    let outcome = tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("the wait ends once the connection closes")
        .unwrap();

    assert!(
        matches!(outcome, Err(ClientError::Disconnect)),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn should_create_a_context_on_the_games_terminal() {
    let (_host, client, _rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;

    let context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    client.shutdown().await;

    assert_eq!(context.terminal_pid(), PID);
}

#[tokio::test]
async fn should_deliver_the_events_of_a_context() {
    let (_host, client, mut rx) = Host::connect(
        env!("CARGO_TARGET_TMPDIR"),
        Arc::new(create_context_replies::<Value, Value>),
    )
    .await;
    let context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    let names = run_line(&context).await;
    let game = receive_messages(&mut rx, 2).await;

    client.shutdown().await;

    assert_eq!(names, CONTEXT_STEP_EVENTS);
    assert!(is::<CreateContextRpc>(&game[0]));
    assert_eq!(
        extract_values::<CreateContextRpc>(&game[0])["program_name"],
        "myprogram"
    );
}
