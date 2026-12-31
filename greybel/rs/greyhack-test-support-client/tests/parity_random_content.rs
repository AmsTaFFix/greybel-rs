use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, create_empty_network, join_fixture, setup_player};
use crate::support::parity_random_content::{collect_game_computers, generate_simulated_computers};
use crate::support::random_content::{count_random_files, find_violations};

#[tokio::test]
async fn should_follow_the_rules_of_random_content_in_the_game_and_the_simulation() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    setup_player(&client).await;

    let kinds = ["Supermercados", "Comisaria", "Bancos"];
    let mut game_computers = Vec::new();

    for index in 0..12 {
        let network = create_empty_network(&client, kinds[index % kinds.len()]).await;
        let snapshot = join_fixture(&client, &network).await;

        game_computers.extend(collect_game_computers(&snapshot));
    }

    let simulated_computers = generate_simulated_computers(12).await;

    assert!(count_random_files(&game_computers) > 0);
    assert!(count_random_files(&simulated_computers) > 0);
    assert_eq!(find_violations(&game_computers), Vec::<String>::new());
    assert_eq!(find_violations(&simulated_computers), Vec::<String>::new());
    client.shutdown();
}
