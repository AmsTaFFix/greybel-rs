use greybel_test_support::game::headless::Game;
use greyhack_test_support_client::GuildSetup;

use crate::support::game::{
    connect_test_client, create_ssh_network_with_kind, join_fixture, setup_player,
};
use crate::support::parity_game_over::collect_traces_while_waiting;
use crate::support::parity_traces::{LEVEL_FIVE, build_trace_script, compare};
use crate::support::remote::build_fixture_account;

#[tokio::test]
async fn should_match_the_game_when_a_script_deletes_a_file_on_a_company_computer() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network_with_kind(&client, "Bancos").await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let snapshot = join_fixture(&client, &network).await;

    let trace_result = compare(&client, &user, &snapshot, &account).await;

    assert_eq!(
        trace_result.1.len(),
        1,
        "the computer is queued for the passive trace"
    );
    assert!(trace_result.0.is_empty());

    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_the_players_guild_owns_the_company() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let suffix = std::process::id() % 10000;
    let bank = client
        .setup_blockchain(&format!("Gu{suffix}"), &format!("u{suffix}"))
        .await
        .unwrap()
        .bank_number
        .clone();
    let network = create_ssh_network_with_kind(&client, "Bancos").await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let snapshot = join_fixture(&client, &network).await;

    client
        .setup_guild(GuildSetup {
            name: format!("Owls{suffix}"),
            bank_account: bank,
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            join: true,
            company_ip: snapshot.public_ip.clone(),
            crown: false,
            shield_ip: String::new(),
            admin_restore_perks: 0,
            admin_restore_off: false,
        })
        .await
        .unwrap();

    let trace_result = compare(&client, &user, &snapshot, &account).await;

    assert!(trace_result.0.is_empty());
    assert!(trace_result.1.is_empty());
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_a_script_deletes_a_file_on_a_computer_that_is_not_its_last_shell()
 {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network_with_kind(&client, "Bancos").await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let snapshot = join_fixture(&client, &network).await;
    let guilds = client
        .query_guilds(std::slice::from_ref(&snapshot.public_ip.clone()))
        .await
        .expect("the guilds are read");
    let script = format!("{}\nuser_input(\"wait\")", build_trace_script(&account));

    let (actual_traces, expected_traces) =
        collect_traces_while_waiting(&client, &user, &snapshot, &guilds, &script).await;

    assert_eq!(actual_traces, expected_traces);
    assert!(actual_traces.0.is_empty(), "no active trace");
    client.shutdown();
}
