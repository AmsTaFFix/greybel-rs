use duplex_provider::Provider;
use greybel_daemon_server::protocol::supervisor::{Release, Retain, Supervisor};
use greybel_test_support::future::poll_ready_output;
use greybel_test_support::memory::Memory;

use super::*;

#[test]
fn should_request_a_stop_when_the_daemon_connection_closes() {
    let (program, daemon, queue) = Memory::create_transports();
    let reporter = TaskReporter::open(&program);
    let daemon_channel = Provider::<Supervisor, _>::new(&daemon, ChannelOptions::default())
        .listen()
        .expect("the daemon listens");

    queue.deliver();
    drop(daemon_channel);
    drop(daemon);
    queue.deliver();

    poll_ready_output(reporter.await_stop_request());
}

#[test]
fn should_refuse_a_retain_once_the_service_stops() {
    let (program, daemon, queue) = Memory::create_transports();
    let reporter = TaskReporter::open(&program);
    let daemon_channel = Provider::<Supervisor, _>::new(&daemon, ChannelOptions::default())
        .listen()
        .expect("the daemon listens");

    queue.deliver();

    let first_retain = daemon_channel.send(&Retain {}).expect("sends the retain");

    queue.deliver();

    let is_retained = reporter.is_retained();
    let can_stop_with_retention = reporter.stop_unless_active();

    daemon_channel.send(&Release {}).expect("sends the release");
    queue.deliver();

    let can_stop = reporter.stop_unless_active();
    let second_retain = daemon_channel.send(&Retain {}).expect("sends the retain");

    queue.deliver();

    assert_eq!(
        (
            poll_ready_output(first_retain).ok(),
            is_retained,
            can_stop_with_retention,
            can_stop,
            poll_ready_output(second_retain).ok()
        ),
        (Some(true), true, false, true, Some(false))
    );
}
