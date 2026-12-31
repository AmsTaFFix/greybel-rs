use greybel_interpreter::RunResult;
use greybel_test_support::greyhack::connect;
use greybel_test_support::interpreter::{
    create_constant_clock, create_inline_provider, create_snapshot_options,
};
use greybel_test_support::local::run_local;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::GreyHackInterpreter;

#[test]
fn should_release_the_objects_of_a_finished_program() {
    run_local(async {
        let server = WorldServer::new(
            World::new(&PlayerOptions::default()).await.unwrap(),
            create_constant_clock(),
        )
        .await
        .unwrap();
        let connection = connect(&server);
        let user = PlayerOptions::default().user;
        let (lines, options) = create_snapshot_options();
        let mut program = GreyHackInterpreter::start(
            &connection,
            &user,
            options,
            create_inline_provider(
                "files = get_shell.host_computer.File(\"/bin\").get_files\nprint files.len > 0",
            ),
        )
        .await
        .expect("the program starts");
        let run = program.run().await;

        assert!(matches!(run, Ok(RunResult::Complete)), "{run:?}");
        assert_eq!(lines.text(), "1");
        assert!(
            server.object_count().await > 2,
            "{}",
            server.object_count().await
        );

        drop(program);

        let (_, options) = create_snapshot_options();
        let _next =
            GreyHackInterpreter::start(&connection, &user, options, create_inline_provider(""))
                .await
                .expect("the next program starts");

        assert_eq!(server.object_count().await, 1);
    });
}
