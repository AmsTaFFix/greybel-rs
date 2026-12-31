use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, setup_player};
use crate::support::parity_lan_devices::{
    KINDS, RuleReport, collect_game_networks, generate_greybel_networks,
};

#[tokio::test]
async fn should_match_the_rules_of_the_random_devices_of_generated_networks() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    setup_player(&client).await;

    // Independent seed-0 worlds can be generated concurrently before the serial game fixture work.
    let expected_reports = std::thread::scope(|scope| {
        let handles: Vec<_> = KINDS
            .iter()
            .map(|(_, kind)| {
                scope.spawn(move || RuleReport::evaluate(&generate_greybel_networks(*kind)))
            })
            .collect();

        handles
            .into_iter()
            .map(|handle| handle.join().expect("the Greybel networks are generated"))
            .collect::<Vec<_>>()
    });

    for ((game_kind, _), expected_report) in KINDS.into_iter().zip(expected_reports) {
        let actual_report = RuleReport::evaluate(&collect_game_networks(&client, game_kind).await);

        assert_eq!(actual_report, expected_report, "{game_kind}");
    }

    client.shutdown();
}
