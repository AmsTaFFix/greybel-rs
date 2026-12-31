use std::sync::Arc;
use std::time::Duration;

use greybel_test_support::port::PortProbe;
use greyhack_message_hook_client::protocol::greyhack::DeploySessionRpc;
use greyhack_message_hook_client::protocol::provider::{
    ContextCompletionRpc, MessageHookNotification, ProfileSupportRpc,
};
use greyhack_message_hook_client::{
    Client, ClientError, ClientOptions, GreybelNotification, Payload,
};
use typedef_core::Bytes;

use crate::support::{
    CONTEXT_STEP_EVENTS, MockMessageHook, PID, connect, connect_context, create_context_options,
    create_options, create_status, handle_context, handle_deploy, handle_eager_context,
    receive_messages, run_line,
};

#[tokio::test]
async fn should_return_the_status_on_a_health_check() {
    let (client, _rx) = connect(Arc::new(|_| vec![create_status()]), None).await;
    let status = client.health_check().await.unwrap();

    client.shutdown().await;
    assert_eq!(status.plugin_version, "1.2.3");
    assert!(status.has_player_client);
}

#[tokio::test]
async fn should_return_the_profile_capability() {
    let (client, _rx) = connect(
        Arc::new(|request| match request {
            MessageHookNotification::ProfileCapabilityRpc(_) => {
                vec![MockMessageHook::create_reply(ProfileSupportRpc {
                    version: 1,
                })]
            }
            _ => Vec::new(),
        }),
        None,
    )
    .await;
    let capability = client.profile_capability().await.unwrap();

    client.shutdown().await;
    assert_eq!(capability.version, 1);
}

#[tokio::test]
async fn should_deliver_a_message_sent_right_before_the_shutdown() {
    // The 8 MiB script exceeds the socket buffers, so the driver needs multiple writes.
    const SCRIPT_BYTES: usize = 8 * 1024 * 1024;

    let (client, mut rx) = connect(Arc::new(|_| Vec::new()), None).await;

    client
        .send(&DeploySessionRpc {
            session_id: "session".into(),
            script: Bytes(vec![0; SCRIPT_BYTES]),
            arguments: Vec::new().into(),
            title: None,
        })
        .await
        .unwrap();
    client.shutdown().await;

    let message = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("the hook receives the message in time");

    assert!(
        matches!(&message, Some(MessageHookNotification::DeploySessionRpc(session)) if session.script.0.len() == SCRIPT_BYTES)
    );
}

#[tokio::test]
async fn should_fail_to_connect_after_retries() {
    let port = PortProbe::find();
    let options = ClientOptions {
        connect_attempts: 2,
        ..create_options(port)
    };
    let error = Client::connect(options).await.unwrap_err();

    assert!(
        matches!(error, ClientError::Connect { attempts: 2, .. }),
        "{error}"
    );
}

#[tokio::test]
async fn should_send_the_deploy_script_its_arguments_and_title_with_a_generated_session_id() {
    let (client, mut rx) = connect(Arc::new(handle_deploy), None).await;
    let deployment = client
        .start_deployment("print 1", &["--record=.r1".to_owned()], Some("doom"))
        .await
        .unwrap();
    let requests = receive_messages(&mut rx, 1).await;

    client.shutdown().await;

    let MessageHookNotification::DeploySessionRpc(request) = &requests[0] else {
        panic!("expected DeploySessionRpc");
    };

    assert_eq!(
        (
            request.session_id.len(),
            request.script.decode_text(),
            request
                .arguments
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            request.title.as_deref()
        ),
        (16, "print 1".to_owned(), vec!["--record=.r1"], Some("doom"))
    );
    assert_eq!(deployment.id(), request.session_id);
}

#[tokio::test]
async fn should_respond_to_each_prompt_and_relay_progress_until_the_script_ends() {
    let (client, _rx) = connect(Arc::new(handle_deploy), None).await;
    let deployment = client.start_deployment("script", &[], None).await.unwrap();
    let mut prompts = Vec::new();
    let mut progress = Vec::new();
    let end = deployment
        .run(
            Duration::from_secs(1),
            |prompt| {
                prompts.push(prompt.to_owned());

                Ok::<_, ()>(if prompts.len() < 3 {
                    format!("command {}", prompts.len())
                } else {
                    String::new()
                })
            },
            |line| progress.push(line.to_owned()),
        )
        .await
        .unwrap();

    client.shutdown().await;

    assert_eq!(
        (prompts, progress, end.map(|end| end.output)),
        (
            vec![
                "ready".to_owned(),
                "after command 1".to_owned(),
                "after command 2".to_owned()
            ],
            vec![
                "started".to_owned(),
                "ran command 1".to_owned(),
                "ran command 2".to_owned()
            ],
            Ok("done".to_owned())
        )
    );
}

#[tokio::test]
async fn should_stop_the_script_when_a_prompt_fails() {
    let (client, mut rx) = connect(Arc::new(handle_deploy), None).await;
    let deployment = client.start_deployment("script", &[], None).await.unwrap();
    let outcome = deployment
        .run(Duration::from_secs(1), |_| Err("refused"), |_| {})
        .await
        .unwrap();
    let requests = receive_messages(&mut rx, 2).await;

    client.shutdown().await;

    assert_eq!(outcome, Err("refused"));
    assert!(matches!(
        requests[1],
        MessageHookNotification::DisposeDeploySessionRpc(_)
    ));
}

#[tokio::test]
async fn should_create_a_context_with_its_program_and_params() {
    let (client, mut rx) = connect(Arc::new(handle_context), None).await;
    let mut options = create_context_options();

    options.is_profile_enabled = true;

    let context = client.create_context(options).await.unwrap();
    let requests = receive_messages(&mut rx, 1).await;

    client.shutdown().await;
    assert_eq!(context.terminal_pid(), PID);

    let MessageHookNotification::CreateContextRpc(create) = &requests[0] else {
        panic!("expected CreateContextRpc")
    };

    assert_eq!(create.program_name, "myprogram");
    assert!(create.profile);

    let params: Vec<String> = create.params.decode_json().unwrap();

    assert_eq!(params, ["a"]);
}

#[tokio::test]
async fn should_deliver_the_events_of_a_context() {
    let (client, context, _rx) = connect_context(Arc::new(handle_context)).await;

    let ids = run_line(&context).await;

    client.shutdown().await;

    assert_eq!(ids, CONTEXT_STEP_EVENTS);
}

#[tokio::test]
async fn should_deliver_what_a_context_prints_before_its_events_are_subscribed_to() {
    let (client, context, _rx) = connect_context(Arc::new(handle_eager_context)).await;

    tokio::time::sleep(Duration::from_millis(200)).await;

    let mut events = context.events();

    let first = tokio::time::timeout(Duration::from_secs(5), events.receive())
        .await
        .unwrap();

    client.shutdown().await;

    let Some(GreybelNotification::PrintSentClientRpc(print)) = first else {
        panic!("expected what the context printed, got {first:?}");
    };

    assert_eq!(print.zip_output.decode_text(), "at once");
}

#[tokio::test]
async fn should_dispose_a_context() {
    let (client, context, mut rx) = connect_context(Arc::new(handle_context)).await;

    run_line(&context).await;

    context.dispose().await.unwrap();

    let requests = receive_messages(&mut rx, 3).await;

    client.shutdown().await;

    assert!(matches!(
        requests[2],
        MessageHookNotification::DisposeContextRpc(_)
    ));
}

#[tokio::test]
async fn should_end_a_stop_at_the_completion_of_a_program_that_ended_meanwhile() {
    let (client, context, _rx) = connect_context(Arc::new(|request| {
        if let MessageHookNotification::DisposeContextRpc(dispose) = request {
            return vec![MockMessageHook::create_reply(ContextCompletionRpc {
                context_id: dispose.context_id.to_string().into(),
                is_failed: false,
                covered_microseconds: Some(7),
            })];
        }

        handle_context(request)
    }))
    .await;
    let start = std::time::Instant::now();
    let covered_microseconds = context.stop(Duration::from_secs(5)).await;

    client.shutdown().await;

    assert_eq!(covered_microseconds.ok(), Some(Some(7)));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[tokio::test]
async fn should_time_out_a_request_without_a_response() {
    let (client, _rx) = connect(Arc::new(|_| vec![]), None).await;
    let error = client.health_check().await.unwrap_err();
    let is_connected = client.is_connected();

    client.shutdown().await;
    assert!(matches!(error, ClientError::Timeout(_)), "{error}");
    assert!(is_connected);
}

#[tokio::test]
async fn should_end_requests_and_subscriptions_when_the_server_disconnects() {
    let (client, _rx) = connect(Arc::new(|_| vec![]), Some(1)).await;
    let mut subscription = client.subscribe(|_| true);
    let error = client.health_check().await.unwrap_err();

    assert!(matches!(error, ClientError::Disconnect), "{error}");
    assert_eq!(subscription.receive().await, None);
    assert!(!client.is_connected());
}

#[tokio::test]
async fn should_fail_requests_after_the_server_disconnected() {
    let (client, _rx) = connect(Arc::new(|_| vec![]), Some(1)).await;
    let mut subscription = client.subscribe(|_| true);
    let _ = client.health_check().await;
    let _ = subscription.receive().await;
    let result = client.health_check().await;

    assert!(matches!(result, Err(ClientError::Disconnect)));
}

#[tokio::test]
async fn should_end_subscriptions_on_shutdown() {
    let (client, _rx) = connect(Arc::new(|_| vec![create_status()]), None).await;
    let mut subscription = client.subscribe(|_| true);

    client.shutdown().await;
    assert_eq!(subscription.receive().await, None);
}

#[tokio::test]
async fn should_fail_requests_after_shutdown() {
    let (client, _rx) = connect(Arc::new(|_| vec![create_status()]), None).await;
    let mut subscription = client.subscribe(|_| true);

    client.shutdown().await;

    let _ = subscription.receive().await;
    let result = client.health_check().await;

    assert!(matches!(result, Err(ClientError::Disconnect)));
}
