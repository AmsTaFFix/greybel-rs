use greybel_test_support::local::run_local;
use greybel_test_support::world::read_persistent_fingerprint;
use greyhack_world::World;

use crate::support::game::create_counting_game;

#[test]
fn should_run_a_program_of_the_game_servers_world() {
    run_local(async {
        let (_server, lines) = create_counting_game().await;

        assert_eq!(*lines.borrow(), ["5"]);
    });
}

#[test]
fn should_reload_what_the_game_server_wrote_as_the_program_ended() {
    run_local(async {
        let (server, _) = create_counting_game().await;
        let database = server.database().expect("a database");
        let reloaded_world = World::load(database).await.expect("reloads");

        let live = server.world().await;

        assert_eq!(
            read_persistent_fingerprint(&reloaded_world).await,
            read_persistent_fingerprint(&live).await
        );
    });
}
