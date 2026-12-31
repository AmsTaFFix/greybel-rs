use std::cell::RefCell;
use std::rc::Rc;

use greybel_daemon_client::DaemonClient;
use greybel_daemon_server::protocol::client::{TaskChange, TaskDescription};

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::stand_in::ProgramStandIn;

/// Task IDs and end flags in arrival order.
struct TaskChangeLog {
    changes: Rc<RefCell<Vec<(u64, bool)>>>,
}

impl TaskChangeLog {
    fn watch(client: &DaemonClient) -> Self {
        let changes = Rc::new(RefCell::new(Vec::new()));

        client.channel().subscribe::<TaskChange>({
            let changes = Rc::clone(&changes);

            move |change, _next| {
                changes
                    .borrow_mut()
                    .push((change.task.id, change.task.end.is_some()));
            }
        });
        client.watch_tasks();

        Self { changes }
    }

    fn find_end_position(&self, task: u64) -> Option<usize> {
        self.changes
            .borrow()
            .iter()
            .position(|&(id, has_ended)| id == task && has_ended)
    }

    fn find_start_position(&self, task: u64) -> Option<usize> {
        self.changes.borrow().iter().position(|&(id, _)| id == task)
    }
}

fn create_service_task() -> TaskDescription {
    TestDaemon::create_start_message(ProgramStandIn::ENDPOINT_SERVICE, &[], Vec::new(), false).task
}

#[test]
fn should_start_a_service_again_when_retain_gets_no_response() {
    run_local(async {
        let toolchains = TestDaemon::create_toolchain_store(
            "shutdown",
            &[TestDaemon::VERSION],
            "endpoint-service",
        );

        ProgramStandIn::install_example(
            &TestDaemon::examples_folder(),
            &toolchains.folder().join(TestDaemon::VERSION),
            "shutdown-service",
            ProgramStandIn::ENDPOINT_SERVICE,
        );

        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let key = TestDaemon::create_world_service_key("shutdown");
        let first = client
            .ensure_service(&key, create_service_task())
            .await
            .expect("starts the service");
        let second = client
            .ensure_service(&key, create_service_task())
            .await
            .expect("starts the service again");
        let found = client.find_service(&key).await.expect("finds the service");
        let first_end = client
            .describe_task(first.task)
            .await
            .expect("describes the first service")
            .end;

        client.stop_service(&key).await.expect("stops the service");

        assert_ne!(second.task, first.task);
        assert_eq!(found.task, second.task);
        assert!(first_end.is_some(), "{first_end:?}");
    });
}

#[test]
fn should_delay_service_restart_after_stop_until_program_exit() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let key = TestDaemon::create_world_service_key("restart");
        let first = client
            .ensure_service(&key, create_service_task())
            .await
            .expect("starts the service");
        let changes = TaskChangeLog::watch(&client);
        // One connection: the daemon handles the stop before the start.
        let (stop_result, second) = tokio::join!(
            client.stop_service(&key),
            client.ensure_service(&key, create_service_task())
        );
        let second = second.expect("starts the service again");

        stop_result.expect("stops the service");
        client.stop_service(&key).await.expect("stops the service");

        let first_end_position = changes
            .find_end_position(first.task)
            .expect("the first service's end");
        let second_start_position = changes
            .find_start_position(second.task)
            .expect("the second service's start");

        assert!(
            first_end_position < second_start_position,
            "{:?}",
            changes.changes.borrow()
        );
    });
}

#[test]
fn should_find_no_service_during_shutdown_after_a_stop() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let key = TestDaemon::create_world_service_key("lookup");
        let first = client
            .ensure_service(&key, create_service_task())
            .await
            .expect("starts the service");
        // One connection: the daemon handles the stop before the lookup.
        let (stop_result, found) =
            tokio::join!(client.stop_service(&key), client.find_service(&key));

        stop_result.expect("stops the service");

        assert!(found.is_err(), "{found:?} while task {} ends", first.task);
    });
}
