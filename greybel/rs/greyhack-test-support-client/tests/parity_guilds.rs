use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{Reward, WorldSeed, generate_license_plate};
use greyhack_test_support_client::GuildSetup;
use greyhack_test_support_client::protocol::test_support::LanNodeKind;

use crate::support::game::{
    connect_test_client, create_police_workstation, create_ssh_network, join_fixture, setup_player,
};
use crate::support::metaxploit::{
    build_fixture_weakness, build_overflow_script, find_computer_library,
    resolve_fixture_reply_weakness,
};
use crate::support::parity::assert_success;
use crate::support::parity_guilds::{LEVEL_FIVE, compare_with_guilds};
use crate::support::remote::{build_fixture_account, build_program_on_computer_script};

#[tokio::test]
async fn should_match_the_game_when_an_overflow_meets_crownshield() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let suffix = std::process::id() % 10000;
    let bank = client
        .setup_blockchain(&format!("Gb{suffix}"), &format!("n{suffix}"))
        .await
        .unwrap()
        .bank_number
        .clone();
    // Use a fresh listed company because reused game worlds retain previously purchased shares.
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let ssh_ip = account.address;
    let ssh_port = account.port;

    join_fixture(&client, &network).await;

    let install_reply = client
        .install_fixture_library(
            &ssh_ip,
            "libssh.so",
            vec![build_fixture_weakness(Reward::Shell, &[], "guest", "")],
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let library = find_computer_library(&snapshot, &ssh_ip, "libssh.so");
    let (address, found_weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let target = Some((ssh_ip.as_str(), ssh_port));
    let scripts = [
        build_overflow_script("", target, address, found_weakness, ""),
        format!(
            "mx = include_lib(\"/lib/metaxploit.so\"); lib = mx.net_use(\"{ssh_ip}\", {ssh_port}).dump_lib; print typeof(lib.overflow(\"0xBAD\", \"missing\"))"
        ),
    ];
    let companies = [snapshot.public_ip.clone()];

    let before_outcomes =
        compare_with_guilds(&client, &user, &snapshot, &companies, &scripts).await;

    assert_success(&before_outcomes);

    assert!(before_outcomes.iter().all(|outcome| {
        !outcome
            .output
            .as_deref()
            .unwrap_or_default()
            .contains("CrownShield")
    }));

    client
        .setup_guild(GuildSetup {
            name: format!("Owls{suffix}"),
            bank_account: bank,
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            join: true,
            company_ip: snapshot.public_ip.clone(),
            crown: true,
            shield_ip: snapshot.public_ip.clone(),
            admin_restore_perks: 0,
            admin_restore_off: false,
        })
        .await
        .unwrap();

    let after_outcomes = compare_with_guilds(&client, &user, &snapshot, &companies, &scripts).await;

    assert_success(&after_outcomes);

    assert!(
        after_outcomes[0]
            .output
            .as_deref()
            .unwrap_or_default()
            .contains("Attack interrupted: this network is protected by CrownShield."),
        "{:?}",
        after_outcomes[0]
    );
    assert!(
        !after_outcomes[1]
            .output
            .as_deref()
            .unwrap_or_default()
            .contains("CrownShield"),
        "{:?}",
        after_outcomes[1]
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_locating_the_vehicle_of_a_protected_administrator() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let suffix = std::process::id() % 10000;
    let bank = client
        .setup_blockchain(&format!("Gc{suffix}"), &format!("m{suffix}"))
        .await
        .unwrap()
        .bank_number
        .clone();

    // Traffic intrinsics require a police computer, so run the program there through SSH.
    let police_network = create_police_workstation(&client).await;
    let account = build_fixture_account(&police_network, "workstation", "ssh", false);
    let local_ip = account.address;
    let port = account.port;
    let root_password = account.root_password;

    join_fixture(&client, &police_network).await;

    let plate = client.setup_traffic().await.unwrap().plate.clone();
    let snapshot = client.network_state().await.unwrap();
    let traffic = snapshot.traffic.as_ref().expect("police traffic state");
    let credentials = snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == traffic.credentials_user)
        .expect("the traffic credentials NPC");
    let password = snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if node.local_ip == credentials.local_ip => {
                computer.users.iter().find_map(|account| {
                    (account.name == traffic.credentials_user).then(|| account.password.clone())
                })
            }
            _ => None,
        })
        .expect("the traffic account password");
    let admin = snapshot
        .admin
        .as_ref()
        .expect("the network's administrator");
    let admin_plate = snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == admin.user && !npc.license_plate.is_empty())
        .map(|npc| npc.license_plate.clone())
        .expect("the police administrator has a vehicle");
    let unknown_plate = generate_license_plate(
        &WorldSeed::new(snapshot.world_secret.to_vec()),
        &snapshot.public_ip,
        "NoSuchNpc",
    );
    let build_locate_script = |plate: &str| {
        build_program_on_computer_script(
            &local_ip,
            port,
            &root_password,
            &format!("locate_{}", plate.to_lowercase()),
            &format!(
                "traffic = include_lib(\"/lib/libtrafficnet.so\"); wait(1.1); print traffic.locate_vehicle({plate:?}, {password:?})"
            ),
        )
    };
    let mut scripts = vec![
        build_locate_script(&plate),
        build_locate_script(&unknown_plate.unwrap_or_default()),
    ];

    scripts.push(build_locate_script(&admin_plate));

    client
        .setup_guild(GuildSetup {
            name: format!("Hawks{suffix}"),
            bank_account: bank,
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            join: true,
            company_ip: snapshot.public_ip.clone(),
            crown: true,
            shield_ip: snapshot.public_ip.clone(),
            admin_restore_perks: 0,
            admin_restore_off: false,
        })
        .await
        .unwrap();

    let companies = [snapshot.public_ip.clone()];
    let outcomes = compare_with_guilds(&client, &user, &snapshot, &companies, &scripts).await;

    assert_success(&outcomes);
    assert!(
        outcomes.iter().all(|outcome| !outcome
            .output
            .as_deref()
            .unwrap_or_default()
            .contains("not registered on any police network")),
        "the program did not run on a police computer: {outcomes:?}"
    );

    assert!(
        outcomes[2]
            .output
            .as_deref()
            .unwrap_or_default()
            .contains("CrownShield provides secure transport"),
        "{:?}",
        outcomes[2]
    );

    client.shutdown();
}
