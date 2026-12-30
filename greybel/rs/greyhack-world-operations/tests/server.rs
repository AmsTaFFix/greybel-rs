use std::rc::Rc;

use duplex_client_driver_worker::{ClientWorker, MemoryPair};
use duplex_core::ErrorCode;
use duplex_provider_driver_worker::ProviderWorker;
use duplex_scheduler::{ManualClock, TokioScheduler};
use duplex_transport::{Error, TransportOptions};
use futures_util::FutureExt;
use greybel_test_support::local::run_local;
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;

use crate::support::program::{
    ClientEnd, EconomyFailure, EndProgram, EndReason, Failure, FileContent, FileGetContent,
    FileSetContent, LaunchFailure, LaunchOutcome, MetaxploitSniffer, MineJobFailure, ObjectId,
    Outcome, PrintLine, ProgramEnd, ProgramPrint, ReleaseObjects, ScriptFailure, StartProgram,
    SubWalletMining,
};
use crate::support::server::{create_notes, create_sub_wallets, include_metaxploit, launch};
use crate::support::{
    Notice, Runtime, connect, create_server, create_server_with_ether, end_process, find_process,
    player_name, settle,
};

#[test]
fn should_share_the_world_between_two_runtimes() {
    run_local(async {
        let server = create_server();
        let (first_runtime, second_runtime) = (connect(&server), connect(&server));
        let (writer, reader) = (
            first_runtime.start("/bin/writer").await,
            second_runtime.start("/bin/reader").await,
        );

        let write_outcome = first_runtime
            .channel
            .send(&FileSetContent {
                program: writer.program,
                file: create_notes(&first_runtime, &writer).await,
                content: "hello".into(),
            })
            .expect("the change is sent")
            .await;
        let read_result = second_runtime
            .channel
            .send(&FileGetContent {
                program: reader.program,
                file: create_notes(&second_runtime, &reader).await,
            })
            .expect("the read is sent")
            .await;

        assert_eq!(write_outcome, Ok(Outcome::True));
        assert_eq!(read_result, Ok(FileContent::Content("hello".to_owned())));
    });
}

#[test]
fn should_drop_an_operation_on_an_object_the_connection_does_not_hold() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let unknown_read_result = runtime
            .channel
            .send(&FileGetContent {
                program: session.program,
                file: ObjectId { id: 999 },
            })
            .expect("the read is sent")
            .await;
        let shell_as_file = runtime
            .channel
            .send(&FileGetContent {
                program: session.program,
                file: session.shell,
            })
            .expect("the read is sent")
            .await;

        assert_eq!(
            unknown_read_result,
            Err(Error::Rejection(ErrorCode::DroppedMessage))
        );
        assert_eq!(
            shell_as_file,
            Err(Error::Rejection(ErrorCode::DroppedMessage))
        );
    });
}

#[test]
fn should_forget_the_objects_a_program_released() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let file = create_notes(&runtime, &session).await;

        runtime
            .channel
            .send(&ReleaseObjects {
                objects: vec![file].into(),
            })
            .expect("the release is sent");

        let read_result = runtime
            .channel
            .send(&FileGetContent {
                program: session.program,
                file,
            })
            .expect("the read is sent")
            .await;

        assert_eq!(
            read_result,
            Err(Error::Rejection(ErrorCode::DroppedMessage))
        );
    });
}

#[test]
fn should_run_a_started_program_as_a_process() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let user = player_name();

        let session = runtime.start("/bin/tool").await;

        assert_eq!(session.user, user);
        assert_eq!(session.home, format!("/home/{user}"));
        assert_eq!(
            find_process(&server, "tool").map(|process| process.user),
            Some(user.clone())
        );

        let end_outcome = runtime
            .channel
            .send(&EndProgram {
                program: session.program,
                reason: ClientEnd::Finished,
            })
            .expect("the end is sent")
            .await;

        assert_eq!(end_outcome, Ok(false));
        assert_eq!(find_process(&server, "tool"), None);
    });
}

#[test]
fn should_end_a_program_whose_process_ended() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        end_process(&server, "tool").await;
        settle().await;

        assert_eq!(
            runtime.program_ends(),
            [ProgramEnd {
                program: session.program,
                reason: EndReason::Closed,
            }]
        );
    });
}

#[test]
fn should_end_the_programs_of_a_runtime_that_disconnects() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);

        runtime.start("/bin/tool").await;

        drop(runtime);
        settle().await;

        assert_eq!(find_process(&server, "tool"), None);
    });
}

#[test]
fn should_release_the_transport_of_a_runtime_that_disconnects() {
    run_local(async {
        let server = create_server();
        let (program, transport) =
            MemoryPair::new(TokioScheduler::new(), ClientWorker, ProviderWorker)
                .prepare(TransportOptions::default(), TransportOptions::default());

        server
            .attach(transport.transport())
            .expect("the game server listens");

        let transport = transport.start().expect("the server's end starts");
        let transport_handle = transport.downgrade();
        let runtime = Runtime::connect(program.start().expect("the program's end starts"));

        drop(transport);
        runtime.start("/bin/tool").await;
        drop(runtime);
        settle().await;

        assert!(transport_handle.upgrade().is_none());
    });
}

#[test]
fn should_print_why_a_launch_is_refused_before_its_response() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let outcome = launch(&runtime, &session, "/bin/missing").await;
        let notices = runtime.notices.borrow().clone();

        assert_eq!(outcome, LaunchOutcome::Refusal);
        assert_eq!(
            notices,
            [Notice::Print(ProgramPrint {
                program: session.program,
                line: PrintLine::LaunchFailure(Failure::Launch(LaunchFailure::CommandNotFound(
                    "/bin/missing".to_owned()
                ))),
            })]
        );
    });
}

#[test]
fn should_end_the_programs_an_ended_program_launched() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let parent = runtime.start("/bin/tool").await;
        let LaunchOutcome::Program { session: child, .. } =
            launch(&runtime, &parent, "/bin/airmon").await
        else {
            panic!("the launch starts /bin/airmon");
        };

        end_process(&server, "tool").await;
        settle().await;

        assert_eq!(
            runtime.program_ends(),
            [
                ProgramEnd {
                    program: parent.program,
                    reason: EndReason::Closed,
                },
                ProgramEnd {
                    program: child.program,
                    reason: EndReason::ParentEnd,
                },
            ]
        );
        assert!(find_process(&server, "airmon").is_none());
    });
}

#[test]
fn should_end_the_children_of_a_program_its_runtime_ended() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let parent = runtime.start("/bin/tool").await;
        let LaunchOutcome::Program { session: child, .. } =
            launch(&runtime, &parent, "/bin/airmon").await
        else {
            panic!("the launch starts /bin/airmon");
        };

        runtime
            .channel
            .send(&EndProgram {
                program: parent.program,
                reason: ClientEnd::Stopped,
            })
            .expect("the end is sent")
            .await
            .expect("the game server responds");
        settle().await;

        assert_eq!(
            runtime.program_ends(),
            [ProgramEnd {
                program: child.program,
                reason: EndReason::ParentEnd,
            }]
        );
        assert!(find_process(&server, "airmon").is_none());
    });
}

#[test]
fn should_fail_the_operations_of_an_ended_program() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let file = create_notes(&runtime, &session).await;
        let end_message = EndProgram {
            program: session.program,
            reason: ClientEnd::Finished,
        };

        runtime
            .channel
            .send(&end_message)
            .expect("the end is sent")
            .await
            .expect("the game server responds");

        let read_result = runtime
            .channel
            .send(&FileGetContent {
                program: session.program,
                file,
            })
            .expect("the read is sent")
            .await;
        let repeat_end = runtime
            .channel
            .send(&end_message)
            .expect("the end is sent")
            .await;

        assert_eq!(
            read_result,
            Err(Error::Failure(ScriptFailure::ProgramEnded))
        );
        assert_eq!(repeat_end, Ok(false));
    });
}

#[test]
fn should_accept_the_acknowledgement_of_a_program_the_game_server_ended() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        end_process(&server, "tool").await;
        settle().await;

        let acknowledge_outcome = runtime
            .channel
            .send(&EndProgram {
                program: session.program,
                reason: ClientEnd::Acknowledged,
            })
            .expect("the end is sent")
            .await;

        assert_eq!(acknowledge_outcome, Ok(false));
        assert_eq!(runtime.program_ends().len(), 1);
    });
}

#[test]
fn should_acknowledge_the_ended_programs_an_acknowledged_program_launched() {
    run_local(async {
        let database = Database::open_in_memory()
            .await
            .expect("the database opens");
        let server = WorldServer::with_database(
            World::new(&PlayerOptions::default())
                .await
                .expect("the world generates"),
            database,
            Rc::new(ManualClock::new_constant()),
        )
        .await
        .expect("the world is written");
        let runtime = connect(&server);
        let parent = runtime.start("/bin/tool").await;
        let LaunchOutcome::Program { session: child, .. } =
            launch(&runtime, &parent, "/bin/airmon").await
        else {
            panic!("the launch starts /bin/airmon");
        };
        let file = create_notes(&runtime, &child).await;

        end_process(&server, "tool").await;
        settle().await;

        let acknowledge_outcome = runtime
            .channel
            .send(&EndProgram {
                program: parent.program,
                reason: ClientEnd::Acknowledged,
            })
            .expect("the end is sent")
            .await;
        let read_result = runtime
            .channel
            .send(&FileGetContent {
                program: child.program,
                file,
            })
            .expect("the read is sent")
            .await;

        assert_eq!(acknowledge_outcome, Ok(true));
        assert_eq!(
            read_result,
            Err(Error::Failure(ScriptFailure::ProgramEnded))
        );
    });
}

#[test]
fn should_stop_the_work_of_a_program_whose_process_ended() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let metaxploit = include_metaxploit(&runtime, &session).await;
        let sniffer = runtime
            .channel
            .send(&MetaxploitSniffer {
                program: session.program,
                metaxploit,
                encode_source: false,
                program_path: "/bin/tool".into(),
            })
            .expect("the sniffer is sent");

        settle().await;

        end_process(&server, "tool").await;

        assert_eq!(
            sniffer.await,
            Err(Error::Failure(ScriptFailure::ProgramEnded))
        );
    });
}

#[test]
fn should_refuse_a_second_mining_process_of_one_program_tree() {
    run_local(async {
        let server = create_server_with_ether();
        let runtime = connect(&server);
        let miner = runtime.start("/bin/miner").await;
        let [alice, bob, carol] = create_sub_wallets(&runtime, &miner, &["alice", "bob", "carol"])
            .await
            .try_into()
            .expect("three sub-wallets");
        let LaunchOutcome::Program { session: child, .. } =
            launch(&runtime, &miner, "/bin/ls").await
        else {
            panic!("ls launches");
        };
        let other_session = runtime.start("/bin/other").await;
        let mut mine_request = runtime
            .channel
            .send(&SubWalletMining {
                program: miner.program,
                sub_wallet: alice,
            })
            .expect("the mining is sent");

        settle().await;

        let refusal = runtime
            .channel
            .send(&SubWalletMining {
                program: child.program,
                sub_wallet: bob,
            })
            .expect("the mining is sent");
        let mut other_mine_request = runtime
            .channel
            .send(&SubWalletMining {
                program: other_session.program,
                sub_wallet: carol,
            })
            .expect("the mining is sent");

        settle().await;

        assert_eq!(
            refusal.now_or_never(),
            Some(Ok(Outcome::Failure(Failure::Economy(
                EconomyFailure::MineJob(MineJobFailure::SecondMineJob)
            ))))
        );
        assert!(
            (&mut other_mine_request).now_or_never().is_none(),
            "another tree's mining waits for its round"
        );
        assert!(
            (&mut mine_request).now_or_never().is_none(),
            "the first mining waits for its round"
        );
    });
}

#[test]
fn should_end_the_programs_and_refuse_new_ones_when_the_game_is_over() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        server
            .change_world(async |world| {
                let computer = world.handle.player();

                world
                    .modules
                    .traces
                    .traces
                    .set_strikes(2)
                    .await
                    .expect("the world writes");
                world
                    .modules
                    .traces
                    .traces
                    .strike_player(computer, greyhack_world_core::TraceKind::Active)
                    .await
                    .expect("the world writes");
            })
            .await;
        settle().await;

        let refused_start = runtime
            .channel
            .send(&StartProgram {
                user: player_name().into(),
                path: Some("/bin/again".into()),
                safe_terminal: false,
            })
            .expect("the program start is sent")
            .await;

        assert_eq!(
            runtime.program_ends(),
            [ProgramEnd {
                program: session.program,
                reason: EndReason::ComputerRemoval,
            }]
        );
        assert!(refused_start.is_err());
        assert!(!server.world().await.has_player());
    });
}
