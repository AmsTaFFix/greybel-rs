use greybel_test_support::game::headless::Game;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_test_support_client::{GuildSetup, TestClient};

use super::game::{connect_test_client, create_old_ssh_network, join_fixture, setup_player};
use super::library_updates::compare_after_report;
use super::mirror::parse_library;
use super::parity::Outcome;
use super::parity_guilds::{LEVEL_FIVE, compare_with_guilds};
use super::remote::find_forwarded_service;

pub async fn find_newest_library(client: &TestClient, name: &str) -> String {
    client
        .network_state()
        .await
        .expect("the network is read")
        .latest_libraries
        .into_iter()
        .find(|content| parse_library(content).is_some_and(|library| library.name() == name))
        .unwrap_or_else(|| panic!("the newest libraries contain {name}"))
}

pub fn build_ssh_version_script(snapshot: &NetworkSnapshot) -> String {
    let port = find_forwarded_service(snapshot, "ssh").expect("a forwarded SSH service");

    format!(
        "mx = include_lib(\"/lib/metaxploit.so\")\nprint mx.net_use(\"{}\", {port}).dump_lib.version",
        snapshot.public_ip
    )
}

pub async fn report_for_guild(admin_restore_off: bool) -> (Vec<Outcome>, Vec<Outcome>, bool) {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let suffix = std::process::id() % 10000;
    let bank = client
        .setup_blockchain(&format!("Gd{suffix}"), &format!("p{suffix}"))
        .await
        .unwrap()
        .bank_number
        .clone();
    let newest_content = find_newest_library(&client, "libssh.so").await;
    let network = create_old_ssh_network(&client).await;
    let snapshot = join_fixture(&client, &network).await;

    client
        .setup_guild(GuildSetup {
            name: format!("Owls{suffix}"),
            bank_account: bank,
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            join: true,
            company_ip: snapshot.public_ip.clone(),
            admin_restore_perks: 1,
            admin_restore_off,
            ..GuildSetup::default()
        })
        .await
        .unwrap();

    let companies = [snapshot.public_ip.clone()];
    let guilds = client.query_guilds(&companies).await.unwrap();
    let admin_restore_off = guilds.guilds.iter().any(|guild| {
        guild
            .admin_restore_exclusions
            .iter()
            .any(|ip| *ip == companies[0])
    });
    let script = build_ssh_version_script(&snapshot);
    let before_outcomes = compare_with_guilds(
        &client,
        &user,
        &snapshot,
        &companies,
        std::slice::from_ref(&script),
    )
    .await;
    let after_outcomes = compare_after_report(
        &client,
        &user,
        &snapshot,
        "libssh.so",
        &newest_content,
        Some(&guilds),
        std::slice::from_ref(&script),
    )
    .await;

    client.shutdown();

    (before_outcomes, after_outcomes, admin_restore_off)
}
