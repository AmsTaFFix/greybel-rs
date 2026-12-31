use greybel_interpreter::InterpreterOptions;
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::greyhack;
use greybel_test_support::interpreter::{capture_stdout, create_constant_clock};
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;

use super::create_world_options;

pub async fn create_counting_game() -> (WorldServer, PrintLog) {
    let player = PlayerOptions::default();
    let database = Database::open_in_memory()
        .await
        .expect("an in-memory database");
    let server = WorldServer::with_database(
        World::generate(&create_world_options(7, 1))
            .await
            .expect("a generated world"),
        database,
        create_constant_clock(),
    )
    .await
    .expect("the world is written to the database");
    let (lines, options) = capture_stdout(InterpreterOptions::new(create_constant_clock()));
    let error = greyhack::run_in_server(
        &server,
        "x = 0\nwhile x < 5\nx = x + 1\nend while\nprint x",
        &player.user,
        true,
        options,
    )
    .await;

    assert_eq!(error, None);

    (server, lines)
}
