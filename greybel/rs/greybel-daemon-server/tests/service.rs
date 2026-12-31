use std::time::Duration;

use duplex_channel::ChannelOptions;
use greybel_daemon_client::{ConnectFailure, DaemonClient, RequestFailure};
use greybel_daemon_server::protocol::client::{
    ChannelRole, Client, DaemonCredentials, RelayChannel, ServiceConnectionFailure, ServiceFailure,
    ServiceKey, ServiceParameter, ServiceScope, ServiceUse, StartFailure, TaskOverview,
};
use greybel_daemon_server::{DaemonAccess, NativeTransport};
use greybel_test_support::TempFolder;
use tokio::net::TcpStream;

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::stand_in::ProgramStandIn;

#[test]
fn should_start_a_service_once_for_concurrent_requests_and_give_the_endpoint_it_reports() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let first_client = daemon.connect_client().await;
        let second_client = daemon.connect_client().await;
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let key = TestDaemon::create_world_service_key("test");
        let (first_info, second_info) = tokio::join!(
            first_client.ensure_service(&key, task.clone()),
            second_client.ensure_service(&key, task.clone())
        );
        let first_info = first_info.expect("starts the service");
        let second_info = second_info.expect("shares the service");
        let task_info = TestDaemon::wait_for(&first_client, first_info.task, |_| true).await;

        assert_eq!(first_info, second_info);
        assert!(
            first_info
                .endpoint
                .as_deref()
                .is_some_and(|endpoint| endpoint.starts_with("127.0.0.1:")),
            "{:?}",
            first_info.endpoint
        );
        assert_eq!(
            (task_info.service, task_info.description.detached),
            (Some(TestDaemon::create_world_service_key("test")), true)
        );

        first_client
            .stop_task(first_info.task)
            .await
            .expect("stops the service");
        TestDaemon::wait_for(&first_client, first_info.task, |task| task.end.is_some()).await;

        let restart_info = first_client
            .ensure_service(&TestDaemon::create_world_service_key("test"), task)
            .await
            .expect("starts it again");

        assert_ne!(restart_info.task, first_info.task);
        first_client
            .stop_task(restart_info.task)
            .await
            .expect("stops the service");
    });
}

#[test]
fn should_stop_a_service_by_key_and_start_it_again_on_the_next_request() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let first_info = client
            .ensure_service(&TestDaemon::create_world_service_key("stop"), task.clone())
            .await
            .expect("starts the service");
        let stop_info = client
            .stop_service(&TestDaemon::create_world_service_key("stop"))
            .await
            .expect("stops the service");

        TestDaemon::wait_for(&client, first_info.task, |task| task.end.is_some()).await;

        let unknown_result = client
            .stop_service(&TestDaemon::create_world_service_key("stop"))
            .await;
        let restart_info = client
            .ensure_service(&TestDaemon::create_world_service_key("stop"), task)
            .await
            .expect("starts it again");

        assert_eq!(stop_info.id, first_info.task);
        assert!(
            matches!(
                unknown_result,
                Err(RequestFailure::Refusal(ServiceFailure::UnknownService))
            ),
            "{unknown_result:?}"
        );
        assert_ne!(restart_info.task, first_info.task);
        client
            .stop_service(&TestDaemon::create_world_service_key("stop"))
            .await
            .expect("stops the service");
    });
}

#[test]
fn should_report_a_service_that_ends_before_it_is_ready() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["quit"],
            Vec::new(),
            false,
        )
        .task;
        let failure = client
            .ensure_service(&TestDaemon::create_world_service_key("quit"), task)
            .await;

        assert!(
            matches!(
                &failure,
                Err(RequestFailure::Refusal(StartFailure::Service { message }))
                    if message.starts_with("it ended before it was ready")
            ),
            "{failure:?}"
        );
    });
}

#[test]
fn should_refuse_a_connection_without_the_daemons_token() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let stream = TcpStream::connect(("127.0.0.1", daemon.access.port))
            .await
            .expect("connects");
        let transport = NativeTransport::prepare_tcp(stream).expect("a transport");
        let channel = duplex_client::Client::<Client, _>::new(
            transport.transport(),
            ChannelOptions::default(),
        )
        .open(&DaemonCredentials {
            token: "guess".to_owned(),
        })
        .expect("opens");
        let _transport = transport.start().expect("the transport starts");
        let close_code = channel.close_event().await;
        let other_token_result = DaemonClient::connect(&DaemonAccess {
            port: daemon.access.port,
            token_file: daemon.access.token_file.with_extension("other"),
        })
        .await;

        assert_eq!(close_code, duplex_core::ErrorCode::Denial);
        assert!(
            matches!(other_token_result, Err(ConnectFailure::NotDaemon { .. })),
            "{:?}",
            other_token_result.err()
        );
    });
}

#[test]
fn should_start_the_services_of_a_task_first_and_pass_their_endpoints() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let mut start_message = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["task"],
            Vec::new(),
            false,
        );

        start_message.services = vec![ServiceUse {
            key: TestDaemon::create_world_service_key("test"),
            task: service.clone(),
            channel: 1,
            endpoint_argument: Some("--world".to_owned()),
            scope: ServiceScope::Shared,
        }]
        .into();

        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let address = client
            .ensure_service(&TestDaemon::create_world_service_key("test"), service)
            .await
            .expect("the service runs")
            .endpoint
            .expect("the service reported its endpoint");

        assert_eq!(task.description.arguments, ["task", "--world", &address]);

        let _ = client.stop_task(task.id).await;
    });
}

#[test]
fn should_retain_a_shared_service_until_the_task_that_uses_it_ends() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["idle"],
            Vec::new(),
            false,
        )
        .task;
        let start_message =
            TestDaemon::create_task_with_shared_service("retained", service.clone());
        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let requester = daemon.connect_client().await;
        let service_task = requester
            .ensure_service(&TestDaemon::create_world_service_key("retained"), service)
            .await
            .expect("the service runs")
            .task;

        requester
            .channel()
            .close(duplex_core::ErrorCode::ClosedChannel);

        // Past the idle timeout and the time the service takes to end.
        tokio::time::sleep(Duration::from_secs(5)).await;

        let is_service_active_with_task = client
            .describe_task(service_task)
            .await
            .expect("describes the service")
            .end
            .is_none();

        client.stop_task(task.id).await.expect("stops the task");
        TestDaemon::wait_for(&client, service_task, |info| info.end.is_some()).await;

        assert!(is_service_active_with_task);
    });
}

#[test]
fn should_retain_a_shared_service_for_the_connection_that_requested_it_until_it_closes() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let observer = daemon.connect_client().await;
        let requester = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["idle"],
            Vec::new(),
            false,
        )
        .task;
        let service_task = requester
            .ensure_service(&TestDaemon::create_world_service_key("reset"), service)
            .await
            .expect("starts the service")
            .task;

        // Past the idle timeout and the time the service takes to end.
        tokio::time::sleep(Duration::from_secs(5)).await;

        let is_service_active_with_requester = observer
            .describe_task(service_task)
            .await
            .expect("describes the service")
            .end
            .is_none();

        requester
            .channel()
            .close(duplex_core::ErrorCode::ClosedChannel);
        TestDaemon::wait_for(&observer, service_task, |info| info.end.is_some()).await;

        assert!(is_service_active_with_requester);
    });
}

#[test]
fn should_start_another_shared_service_for_a_task_while_the_previous_one_stops() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["idle"],
            Vec::new(),
            false,
        )
        .task;
        let requester = daemon.connect_client().await;
        let previous = requester
            .ensure_service(
                &TestDaemon::create_world_service_key("stopping"),
                service.clone(),
            )
            .await
            .expect("starts the service");

        requester
            .channel()
            .close(duplex_core::ErrorCode::ClosedChannel);

        // The idle timeout has passed, and the service takes seconds more to end.
        tokio::time::sleep(Duration::from_secs(2)).await;

        let start_message = TestDaemon::create_task_with_shared_service("stopping", service);
        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let has_previous_ended = client
            .describe_task(previous.task)
            .await
            .expect("describes the previous service")
            .end
            .is_some();

        let _ = client.stop_task(task.id).await;

        assert_eq!(
            (
                task.description.arguments.last() == previous.endpoint.as_ref(),
                has_previous_ended
            ),
            (false, true)
        );
    });
}

#[test]
fn should_stop_a_service_of_a_task_alone_when_the_task_ends() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let mut start_message = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["task"],
            Vec::new(),
            false,
        );

        start_message.services = vec![ServiceUse {
            key: TestDaemon::create_world_service_key("private"),
            task: service,
            channel: 1,
            endpoint_argument: Some("--world".to_owned()),
            scope: ServiceScope::Task,
        }]
        .into();

        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let services: Vec<TaskOverview> = client
            .list_tasks()
            .await
            .expect("lists the tasks")
            .into_iter()
            .filter(|info| info.id != task.id && info.program == ProgramStandIn::ENDPOINT_SERVICE)
            .collect();

        assert_eq!(services.len(), 1, "{services:?}");
        assert!(services[0].end.is_none());

        client.stop_task(task.id).await.expect("stops the task");
        TestDaemon::wait_for(&client, services[0].id, |info| info.end.is_some()).await;

        assert!(
            matches!(
                client
                    .connect_service(
                        &TestDaemon::create_world_service_key("private"),
                        &[RelayChannel {
                            channel: 1,
                            program_role: ChannelRole::Provider,
                        }],
                    )
                    .await,
                Err(RequestFailure::Refusal(
                    ServiceConnectionFailure::UnknownService
                ))
            ),
            "a task's exclusive service isn't shared"
        );
    });
}

#[test]
fn should_end_task_and_services_on_requester_disconnect_at_startup() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let service = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["slow"],
            Vec::new(),
            true,
        )
        .task;
        let mut start_message = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["task"],
            Vec::new(),
            false,
        );

        start_message.services = vec![ServiceUse {
            key: TestDaemon::create_world_service_key("private"),
            task: service,
            channel: 1,
            endpoint_argument: Some("--world".to_owned()),
            scope: ServiceScope::Task,
        }]
        .into();

        let start =
            tokio::task::spawn_local(async move { client.start_task(&start_message).await });

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        start.abort();

        let _ = start.await;

        let observer = daemon.connect_client().await;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);

        loop {
            let tasks = observer.list_tasks().await.expect("lists the tasks");
            let active: Vec<&TaskOverview> =
                tasks.iter().filter(|task| task.end.is_none()).collect();

            if active.is_empty() && !tasks.is_empty() {
                break;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "every task of the closed connection ends: {tasks:?}"
            );
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    });
}

#[test]
fn should_share_one_service_for_a_folder_however_its_path_is_written() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let folder = TempFolder::new("greybel-service-folder", [("worlds/.keep", "")]);
        let create_key = |path: String| ServiceKey {
            name: "world".to_owned(),
            parameters: vec![
                ServiceParameter::Text {
                    value: "test".to_owned(),
                },
                ServiceParameter::Folder { path },
            ],
        };
        let worlds = folder.path().join("worlds");
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let service = client
            .ensure_service(&create_key(worlds.display().to_string()), task.clone())
            .await
            .expect("starts the service");
        let equivalent_service = client
            .ensure_service(
                &create_key(format!(
                    "{}{}..{}worlds{}.{}",
                    folder.path().join("missing").display(),
                    std::path::MAIN_SEPARATOR,
                    std::path::MAIN_SEPARATOR,
                    std::path::MAIN_SEPARATOR,
                    std::path::MAIN_SEPARATOR,
                )),
                task.clone(),
            )
            .await
            .expect("shares the service");
        let refusal = client
            .ensure_service(&create_key("worlds".to_owned()), task)
            .await;
        let lookup = client
            .find_service(&create_key(format!(
                "{}{}",
                worlds.display(),
                std::path::MAIN_SEPARATOR
            )))
            .await
            .expect("finds the service");
        let task_service_key = client
            .describe_task(service.task)
            .await
            .expect("describes the service's task")
            .service;

        client
            .stop_service(&create_key(worlds.display().to_string()))
            .await
            .expect("stops the service");

        assert_eq!(
            (equivalent_service.task, lookup.task),
            (service.task, service.task)
        );
        assert_eq!(
            task_service_key,
            Some(create_key(worlds.display().to_string()))
        );
        assert!(
            matches!(
                &refusal,
                Err(RequestFailure::Refusal(StartFailure::RelativeFolder { path })) if path == "worlds"
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_share_one_service_per_port() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let create_key = |port: u16| ServiceKey {
            name: "game-watch".to_owned(),
            parameters: vec![ServiceParameter::Port { port }],
        };
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let service = client
            .ensure_service(&create_key(7777), task.clone())
            .await
            .expect("starts the service");
        let same_port_service = client
            .ensure_service(&create_key(7777), task.clone())
            .await
            .expect("shares the service");
        let other_port_service = client
            .ensure_service(&create_key(7778), task)
            .await
            .expect("starts another service");

        client
            .stop_service(&create_key(7777))
            .await
            .expect("stops the service");
        client
            .stop_service(&create_key(7778))
            .await
            .expect("stops the other service");

        assert_eq!(same_port_service.task, service.task);
        assert_ne!(other_port_service.task, service.task);
    });
}

#[cfg(windows)]
#[test]
fn should_share_one_service_for_a_folder_in_another_letter_case_and_pass_on_the_path_as_written() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let folder = TempFolder::new("greybel-service-case", [("Worlds/.keep", "")]);
        let create_key = |path: String| ServiceKey {
            name: "world".to_owned(),
            parameters: vec![ServiceParameter::Folder { path }],
        };
        let worlds = folder.path().join("Worlds").display().to_string();
        let task = TestDaemon::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &[],
            Vec::new(),
            false,
        )
        .task;
        let service = client
            .ensure_service(&create_key(worlds.clone()), task.clone())
            .await
            .expect("starts the service");
        let other_case = client
            .ensure_service(&create_key(worlds.to_uppercase().replace('\\', "/")), task)
            .await
            .expect("shares the service");
        let task_service_key = client
            .describe_task(service.task)
            .await
            .expect("describes the service's task")
            .service;

        client
            .stop_service(&create_key(worlds.clone()))
            .await
            .expect("stops the service");

        assert_eq!(other_case.task, service.task);
        assert_eq!(task_service_key, Some(create_key(worlds)));
    });
}
