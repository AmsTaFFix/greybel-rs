use greybel_test_support::future::block_on;
use greybel_test_support::greyhack;
use greybel_test_support::interpreter::{create_constant_clock, create_snapshot_options};
use greybel_test_support::local::run_local;
use greybel_test_support::world::read_persistent_fingerprint;
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;

use crate::support::create_world_options;
use crate::support::scripts::{
    CHANGES, CHECKS, ERRORS, GAME_ERRORS, capture_output, report_errors, run_from_database,
    run_in_new_world, run_on_host,
};

#[test]
fn should_print_what_every_script_fixture_prints() {
    insta::glob!("fixtures/scripts/*.src", |path| {
        let code = std::fs::read_to_string(path).expect("a fixture");
        let output = capture_output(&code, false);
        insta::assert_snapshot!(output);
    });
}

#[test]
fn should_report_every_intrinsic_error() {
    let snapshot = report_errors(ERRORS, false);

    insta::assert_snapshot!(snapshot);
}

#[test]
fn should_print_what_every_game_script_fixture_prints() {
    insta::glob!("fixtures/game/*.src", |path| {
        let code = std::fs::read_to_string(path).expect("a fixture");
        let output = capture_output(&code, true);
        insta::assert_snapshot!(output);
    });
}

#[test]
fn should_report_every_game_intrinsic_error() {
    let snapshot = report_errors(GAME_ERRORS, true);

    insta::assert_snapshot!(snapshot);
}

#[test]
fn should_print_nothing_while_changing_the_world() {
    block_on(async {
        let options = create_world_options(9, 2);
        let database = Database::open_in_memory().await.expect("database");
        let output = run_in_new_world(&options, &database, CHANGES);

        assert_eq!(output, String::new());
    });
}

#[test]
fn should_continue_the_saved_world_in_a_fresh_interpreter() {
    block_on(async {
        let options = create_world_options(9, 2);
        let database = Database::open_in_memory().await.expect("database");

        run_in_new_world(&options, &database, CHANGES);

        let output = run_from_database(&database, CHECKS);

        assert_eq!(output, "1\n1\n4");
    });
}

#[test]
fn should_not_see_the_saved_changes_in_a_fresh_world() {
    block_on(async {
        let options = create_world_options(9, 2);
        let database = Database::open_in_memory().await.expect("database");

        run_in_new_world(&options, &database, CHANGES);
        run_from_database(&database, CHECKS);

        let output = run_in_new_world(
            &options,
            &database,
            r#"
                print get_shell.host_computer.File(home_dir + "/kept.txt") != null
                print __get_internal_greybel().networks.indexOf("5.5.5.5") == null
                print __get_internal_greybel().networks.len
            "#,
        );

        assert_eq!(output, "0\n1\n3");
    });
}

#[test]
fn should_print_success_of_an_admin_snapshot() {
    block_on(async {
        let options = create_world_options(4, 2);
        let database = Database::open_in_memory().await.expect("database");
        let output = run_in_new_world(
            &options,
            &database,
            "print __get_internal_greybel().snapshot",
        );

        assert_eq!(output, "1");
    });
}

#[test]
fn should_load_what_an_admin_snapshot_wrote() {
    run_local(async {
        let database = Database::open_in_memory().await.expect("database");
        let server = WorldServer::with_database(
            World::generate(&create_world_options(4, 2))
                .await
                .expect("a generated world"),
            database,
            create_constant_clock(),
        )
        .await
        .expect("the world is written to the database");
        let (_, options) = create_snapshot_options();
        let user = PlayerOptions::default().user;
        let code = "print __get_internal_greybel().snapshot";

        greyhack::run_in_server(&server, code, &user, true, options).await;

        let reloaded_world = World::load(server.database().expect("a database"))
            .await
            .expect("load");

        let live = server.world().await;

        assert_eq!(
            read_persistent_fingerprint(&reloaded_world).await,
            read_persistent_fingerprint(&live).await
        );
    });
}

#[test]
fn should_turn_the_admin_object_off() {
    let world = block_on(World::new(&PlayerOptions::default())).expect("a world");
    let (output, _, _) = run_on_host("print __get_internal_greybel()", world, false);

    assert_eq!(output, "null");
}

#[test]
fn should_share_the_utility_and_leave_admin_so_unavailable() {
    let world = block_on(World::new(&PlayerOptions::default())).expect("a world");
    let (output, error, _) = run_on_host(
        "print [__get_internal_greybel() == __get_internal_greybel(), include_lib(\"admin.so\")]",
        world,
        true,
    );

    assert_eq!(error, None);
    assert_eq!(output, "[1, null]");
}
