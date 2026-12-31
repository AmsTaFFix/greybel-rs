use std::rc::Rc;
use std::time::Duration;

use duplex_provider_driver_stream::{ProviderStream, StreamOptions};
use duplex_scheduler::TokioScheduler;
use greybel_test_support::local::run_local;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_host::protocol::ResetFailure;
use greyhack_world_host::{WorldGeneration, WorldHost, WorldSource};
use greyhack_world_operations::WorldServer;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

use crate::support::{EVENT_LIMIT, GameServerProcess, open_connection, run};

struct ResetFailureSource;

impl WorldSource for ResetFailureSource {
    fn regenerate(&self) -> WorldGeneration<'_> {
        Box::pin(async { Err(ResetFailure::Persistent) })
    }
}

#[test]
fn should_share_the_world_between_the_programs_of_separate_runtimes() {
    let process = GameServerProcess::start();

    run_local(async {
        let writer = process.connect().await;
        let reader = process.connect().await;

        let write_output = run(
            &writer,
            "computer = get_shell.host_computer\nprint computer.touch(home_dir, \"shared.txt\")\nprint computer.File(home_dir + \"/shared.txt\").set_content(\"from the writer\")",
        )
        .await;
        let read_output = run(
            &reader,
            "print get_shell.host_computer.File(home_dir + \"/shared.txt\").get_content",
        )
        .await;

        assert_eq!(write_output, "1\n1");
        assert_eq!(read_output, "from the writer");
    });
}

#[test]
fn should_release_the_connection_and_socket_of_each_runtime_that_disconnects() {
    run_local(async {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("the port is bound");
        let address = listener.local_addr().expect("its address");
        let world = World::from_seed("test", &PlayerOptions::default())
            .await
            .expect("the world generates");
        let host = WorldHost::new(
            "test",
            WorldServer::new(world, Rc::new(TokioScheduler::new()))
                .await
                .expect("the server opens"),
            Box::new(ResetFailureSource),
            TokioScheduler::new(),
            Box::new(|| {}),
        );
        let mut transport_handles = Vec::new();

        for index in 0..20 {
            let (client, server_stream) =
                tokio::join!(TcpStream::connect(address), listener.accept());
            let transport = ProviderStream::prepare_tcp(
                server_stream.expect("a runtime connects").0,
                StreamOptions::default(),
            )
            .expect("the connection is set up");

            host.attach(transport.transport())
                .expect("the host listens");

            let transport = transport.start().expect("the transport starts");

            transport_handles.push(transport.downgrade());

            let connection = open_connection(client.expect("the runtime connects"))
                .expect("the connection is set up");

            if index % 2 == 0 {
                assert_eq!(run(&connection, "print 1").await, "1");
            }
        }

        let count_open_transports = || {
            transport_handles
                .iter()
                .filter(|transport| transport.upgrade().is_some())
                .count()
        };
        let _ = timeout(EVENT_LIMIT, async {
            while count_open_transports() > 0 || host.connection_count() > 0 {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;

        assert_eq!((count_open_transports(), host.connection_count()), (0, 0));
    });
}
