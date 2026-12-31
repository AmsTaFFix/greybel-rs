use duplex_channel::ChannelOptions;
use duplex_client::Client;
use duplex_core::ErrorCode;
use greybel_daemon_server::protocol::client::{ChannelRole, TaskEnd};

use crate::support::builder::Editor;
use crate::support::daemon::{TestDaemon, run_local};
use crate::support::relay::{create_relay, create_transform};
use crate::support::stand_in::ProgramStandIn;

#[test]
fn should_relay_a_programs_own_protocol_to_the_controlling_client() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start_task(&TestDaemon::create_start_message(
                ProgramStandIn::RELAYED_BUILDER,
                &[],
                vec![create_relay::<Editor>(ChannelRole::Provider)],
                false,
            ))
            .await
            .expect("starts the builder");
        let editor = Client::<Editor, _>::new(client.transport(), ChannelOptions::default())
            .connect()
            .expect("the editor connects");
        let code = editor
            .send(&create_transform("print(1 + 2)"))
            .expect("sends the transform")
            .await;

        assert_eq!(
            (task.has_controller, code.as_deref()),
            (true, Ok("print(1+2)"))
        );
    });
}

#[test]
fn should_end_a_task_with_its_controlling_client_unless_detached() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let observer = daemon.connect_client().await;
        let mut ends = Vec::new();

        for detached in [false, true] {
            let client = daemon.connect_client().await;
            let task = client
                .start_task(&TestDaemon::create_start_message(
                    ProgramStandIn::RELAYED_BUILDER,
                    &[],
                    vec![create_relay::<Editor>(ChannelRole::Provider)],
                    detached,
                ))
                .await
                .expect("starts the builder");

            client.channel().close(ErrorCode::ClosedChannel);

            let task = TestDaemon::wait_for(&observer, task.id, |task| !task.has_controller).await;

            tokio::time::sleep(std::time::Duration::from_millis(200)).await;

            let task = TestDaemon::wait_for(&observer, task.id, |_| true).await;

            ends.push(task.end.clone());
            observer.stop_task(task.id).await.ok();
        }

        assert_eq!(
            ends,
            vec![
                Some(TaskEnd::Termination {
                    reason: "its controlling connection closed".to_owned(),
                }),
                None,
            ]
        );
    });
}

#[test]
fn should_transfer_task_control_to_another_client() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let first_client = daemon.connect_client().await;
        let task = first_client
            .start_task(&TestDaemon::create_start_message(
                ProgramStandIn::RELAYED_BUILDER,
                &[],
                vec![create_relay::<Editor>(ChannelRole::Provider)],
                false,
            ))
            .await
            .expect("starts the builder");
        let first_editor = Client::<Editor, _>::new(
            first_client.transport(),
            ChannelOptions::without_health_checks(),
        )
        .connect()
        .expect("the first editor connects");
        let first_code = first_editor
            .send(&create_transform("print(1 + 1)"))
            .expect("sends the transform")
            .await;
        let second_client = daemon.connect_client().await;
        let attached_task = second_client
            .attach_task(task.id)
            .await
            .expect("attaches the task");
        let first_close_code = first_editor.close_event().await;
        let second_editor = Client::<Editor, _>::new(
            second_client.transport(),
            ChannelOptions::without_health_checks(),
        )
        .connect()
        .expect("the second editor connects");
        let second_code = second_editor
            .send(&create_transform("print(2 + 3)"))
            .expect("sends the transform")
            .await;
        let detach_result = first_client.detach_task(task.id).await;

        assert_eq!(
            (
                first_code.as_deref(),
                attached_task.has_controller,
                first_close_code,
                second_code.as_deref(),
                detach_result.is_err()
            ),
            (
                Ok("print(1+1)"),
                true,
                ErrorCode::ConnectionLoss,
                Ok("print(2+3)"),
                true
            )
        );

        second_client
            .stop_task(task.id)
            .await
            .expect("stops the task");
    });
}
