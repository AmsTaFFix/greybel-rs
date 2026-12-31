use std::fmt::Write as _;

use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{Reward, WorldSeed, generate_license_plate};
use greyhack_test_support_client::protocol::test_support::{LanNodeKind, NetworkSnapshot};

use crate::support::game::{
    connect_test_client, create_adminless_fridge_network, create_empty_network,
    create_fridge_network, create_police_workstation, find_fixture_target, join_fixture,
    setup_player,
};
use crate::support::metaxploit::{
    build_fixture_weakness, build_overflow_script, collect_player_libraries, find_computer_library,
    find_weakness, resolve_fixture_reply_weakness,
};
use crate::support::parity::{
    assert_success, compare_in_snapshot, compare_with_label, compare_with_wait_clock,
};
use crate::support::remote::{build_fixture_account, format_script_string};

#[tokio::test]
async fn should_match_intrinsics_for_appliance_and_traffic_rewards() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let rewards = [
        ("libsmartappliance.so", Reward::OverrideSettings),
        ("libtrafficnet.so", Reward::TrafficLightControl),
    ];

    for (name, reward) in rewards {
        client
            .install_library("", name, u8::try_from(reward.code()).unwrap())
            .await
            .unwrap();
    }

    let build_local_scripts = |snapshot: &NetworkSnapshot| -> Vec<String> {
        rewards
            .iter()
            .map(|(name, reward)| {
                let path = format!("/lib/{name}");
                let library = collect_player_libraries(snapshot)
                    .into_iter()
                    .find(|(file, _)| *file == path)
                    .map(|(_, library)| library)
                    .expect("the installed library");
                let (address, weakness) =
                    find_weakness(&library, |weakness| weakness.reward == *reward)
                        .expect("the library has the reward");

                build_overflow_script(&path, None, address, weakness, "")
            })
            .collect()
    };
    let snapshot = client.network_state().await.unwrap();

    compare_in_snapshot(&client, &user, &snapshot, &build_local_scripts(&snapshot)).await;

    let police_network = create_empty_network(&client, "Comisaria").await;
    let snapshot = join_fixture(&client, &police_network).await;

    compare_in_snapshot(&client, &user, &snapshot, &build_local_scripts(&snapshot)).await;

    let appliances = create_fridge_network(&client).await;
    let target = find_fixture_target(&appliances, "fridge");
    let fridge = target.local_ip.clone();
    let port = target.services[0].internal_port;

    join_fixture(&client, &appliances).await;

    let install_reply = client
        .install_fixture_library(
            &fridge,
            "libsmartappliance.so",
            vec![build_fixture_weakness(
                Reward::OverrideSettings,
                &[],
                "guest",
                "",
            )],
            false,
        )
        .await
        .unwrap();

    client.lock_appliance(&fridge).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let library = find_computer_library(&snapshot, &fridge, "libsmartappliance.so");
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let script = build_overflow_script("", Some((&fridge, port)), address, weakness, "");

    compare_in_snapshot(&client, &user, &snapshot, &[format!("{script}; {script}")]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_traffic_lights_over_a_remote_shell() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let police_network = create_police_workstation(&client).await;
    let account = build_fixture_account(&police_network, "workstation", "ssh", false);
    let local_ip = account.address;
    let port = account.port;
    let password = account.root_password;

    join_fixture(&client, &police_network).await;

    let install_reply = client
        .install_fixture_library(
            &local_ip,
            "libtrafficnet.so",
            vec![build_fixture_weakness(
                Reward::TrafficLightControl,
                &[],
                "guest",
                "",
            )],
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let library = find_computer_library(&snapshot, &local_ip, "libtrafficnet.so");
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let source = format!(
        "mx = include_lib(\"/root/metaxploit.so\"); lib = mx.load(\"/lib/libtrafficnet.so\"); result = lib.overflow(\"{address}\", \"{}\", \"\"); print typeof(result)",
        weakness.unsec_value
    );
    let source = format_script_string(&source);
    let script = format!(
        "remote = get_shell.connect_service(\"{local_ip}\", {port}, \"root\", \"{password}\"); print typeof(remote); print remote.scp(\"/lib/metaxploit.so\", \"/root\", get_shell, 1); pc = remote.host_computer; pc.touch(\"/root\", \"traffic.src\"); print pc.File(\"/root/traffic.src\").set_content({source}); print remote.build(\"/root/traffic.src\", \"/root\"); print remote.launch(\"/root/traffic\")"
    );
    let outcomes = compare_in_snapshot(&client, &user, &snapshot, &[script]).await;

    assert_success(&outcomes);
    assert!(
        outcomes[0]
            .output
            .as_deref()
            .is_some_and(|output| output.contains("Traffic lights override ready")),
        "the program on the police computer did not run the overflow: {outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_smart_appliance_settings() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_adminless_fridge_network(&client).await;
    let target = find_fixture_target(&network, "fridge");
    let fridge = target.local_ip.clone();
    let port = target.services[0].internal_port;

    join_fixture(&client, &network).await;

    let install_reply = client
        .install_fixture_library(
            &fridge,
            "libsmartappliance.so",
            vec![
                build_fixture_weakness(Reward::OverrideSettings, &[], "guest", ""),
                build_fixture_weakness(Reward::Shell, &[], "normal_user", ""),
            ],
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();

    assert!(snapshot.admin.is_none(), "smart-appliance-settings");

    let library = find_computer_library(&snapshot, &fridge, "libsmartappliance.so");
    let (unlock_zone, unlock_weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let (shell_zone, shell_weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[1]);
    // Normal-user homes are random, so use the first writable home.
    let folder = match shell_weakness.user.as_str() {
        "root" => "folder = \"/root\"".to_owned(),
        "guest" => "folder = \"/home/guest\"".to_owned(),
        _ => "folder = \"\"
for home in pc.File(\"/home\").get_folders
if pc.touch(home.path, \"app.src\") == 1 then
folder = home.path
break
end if
end for"
            .to_owned(),
    };
    let program = format_script_string(
        "app = include_lib(\"/lib/libsmartappliance.so\")
print typeof(app)
print app.model
print app.set_alarm(1)
print app.override_settings(900, 200)
print app.set_alarm(0)
print app.override_settings(0, 0)
print app.override_settings(900, 200)",
    );
    let build_fridge_script = |source: &str| {
        let binary = source.strip_suffix(".src").expect("the source suffix");

        format!(
            "shell = mx.net_use(\"{fridge}\", {port}).dump_lib.overflow(\"{shell_zone}\", \"{}\")
print typeof(shell)
pc = shell.host_computer
{folder}
pc.touch(folder, \"{source}\")
print pc.File(folder + \"/{source}\").set_content({program})
print shell.build(folder + \"/{source}\", folder)
print shell.launch(folder + \"/{binary}\")",
            shell_weakness.unsec_value
        )
    };
    let locked_script = format!(
        "mx = include_lib(\"/lib/metaxploit.so\")\n{}",
        build_fridge_script("app.src")
    );
    let unlock_script =
        build_overflow_script("", Some((&fridge, port)), unlock_zone, unlock_weakness, "");
    let unlocked_script = format!("{unlock_script}\n{}", build_fridge_script("app2.src"));
    let outcomes = compare_with_label(
        &client,
        &user,
        &snapshot,
        "smart-appliance-settings",
        &[locked_script, unlocked_script],
    )
    .await;

    assert_success(&outcomes);
    assert!(
        outcomes.iter().all(|outcome| outcome
            .output
            .as_deref()
            .is_some_and(|output| !output.contains("Error"))),
        "the program on the fridge failed: {outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_guest_home_permissions_on_a_fridge() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_fridge_network(&client).await;
    let target = find_fixture_target(&network, "fridge");
    let fridge = target.local_ip.clone();
    let port = target.services[0].internal_port;

    join_fixture(&client, &network).await;
    client.promote_admin(&network.public_ip).await.unwrap();

    let install_reply = client
        .install_fixture_library(
            &fridge,
            "libsmartappliance.so",
            vec![
                build_fixture_weakness(Reward::OverrideSettings, &[], "guest", ""),
                build_fixture_weakness(Reward::Shell, &[], "normal_user", ""),
            ],
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();

    assert!(snapshot.admin.is_some(), "fridge-guest-home-permissions");

    let library = find_computer_library(&snapshot, &fridge, "libsmartappliance.so");
    let (unlock_zone, unlock_weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let (zone, weakness) = resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[1]);
    let script = format!(
        "mx = include_lib(\"/lib/metaxploit.so\"); shell = mx.net_use(\"{fridge}\", {port}).dump_lib.overflow(\"{zone}\", \"{}\"); pc = shell.host_computer; for home in pc.File(\"/home\").get_folders; print [home.path, home.owner, home.group, home.permissions, pc.touch(home.path, \"x.src\")]; end for",
        weakness.unsec_value
    );
    let unlock_script =
        build_overflow_script("", Some((&fridge, port)), unlock_zone, unlock_weakness, "");
    let scripts = [script.clone(), format!("{unlock_script}\n{script}")];

    let outcomes = compare_with_label(
        &client,
        &user,
        &snapshot,
        "fridge-guest-home-permissions",
        &scripts,
    )
    .await;

    assert!(
        outcomes[0]
            .output
            .as_deref()
            .is_some_and(|output| output.contains("attack intercepted by administrator")),
        "fridge-guest-home-permissions was not intercepted: {outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_traffic_cameras_and_accidents() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    // Only police workstations normally have `libtrafficnet.so`.
    client
        .install_library(
            "",
            "libtrafficnet.so",
            u8::try_from(Reward::TrafficLightControl.code()).unwrap(),
        )
        .await
        .unwrap();

    let initial_snapshot = client.network_state().await.unwrap();
    let non_police_script = r#"traffic = include_lib("/lib/libtrafficnet.so")
print traffic.get_credentials_info
print traffic.camera_link_system
print traffic.locate_vehicle("bad", "bad")"#
        .to_owned();

    assert_success(
        &compare_in_snapshot(&client, &user, &initial_snapshot, &[non_police_script]).await,
    );

    // Traffic intrinsics require a police computer, so run these steps there through SSH.
    let police_network = create_police_workstation(&client).await;
    let account = build_fixture_account(&police_network, "workstation", "ssh", false);
    let address = account.address;
    let port = account.port;
    let root_password = account.root_password;

    join_fixture(&client, &police_network).await;

    let plate = client.setup_traffic().await.unwrap().plate.clone();
    let snapshot = client.network_state().await.unwrap();
    let build_police_script = |name: &str, source: &str| {
        let source = format_script_string(source);

        // Print login failures before the remote lookup to make connection errors visible.
        format!(
            "remote = get_shell.connect_service(\"{address}\", {port}, \"root\", \"{root_password}\")
print remote
if typeof(remote) == \"shell\" then
pc = remote.host_computer
pc.touch(\"/root\", \"{name}.src\")
pc.File(\"/root/{name}.src\").set_content({source})
remote.build(\"/root/{name}.src\", \"/root\")
print remote.launch(\"/root/{name}\")
else
print \"remote login failed\"
end if"
        )
    };
    let traffic = snapshot.traffic.as_ref().expect("police traffic state");
    let credentials_npc = snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == traffic.credentials_user)
        .expect("the traffic credentials NPC");
    let password = snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if node.local_ip == credentials_npc.local_ip => {
                computer.users.iter().find_map(|user| {
                    (user.name == traffic.credentials_user).then(|| user.password.clone())
                })
            }
            _ => None,
        })
        .expect("the traffic account password");
    let out_of_sight_plate = snapshot
        .npcs
        .iter()
        .find(|npc| {
            !npc.is_commuting && !npc.license_plate.is_empty() && npc.license_plate != plate
        })
        .map(|npc| npc.license_plate.clone())
        .expect("a second police NPC with a plate is not commuting");
    let unknown_plate = generate_license_plate(
        &WorldSeed::new(snapshot.world_secret.to_vec()),
        &snapshot.public_ip,
        "NoSuchNpc",
    )
    .expect("a plate for a police network address");
    let mut source = format!(
        r#"traffic = include_lib("/lib/libtrafficnet.so")
print traffic.get_credentials_info
print traffic.camera_link_system
print traffic.camera_link_system
print traffic.locate_vehicle("bad", {plate:?})
print traffic.locate_vehicle("bad", {password:?})
print traffic.locate_vehicle({unknown_plate:?}, {password:?})"#
    );

    let _ = write!(
        source,
        "\nprint traffic.locate_vehicle({out_of_sight_plate:?}, {password:?})"
    );

    let _ = write!(
        source,
        "\nwait(1.1)\nprint traffic.locate_vehicle({plate:?}, {password:?})"
    );

    // `camera_link_system` and `locate_vehicle` share a one-second throttle.
    let registered_outcomes = compare_with_wait_clock(
        &client,
        &user,
        &snapshot,
        &[build_police_script("cameras", &source)],
    )
    .await;

    assert_success(&registered_outcomes);

    let mut police_outcomes = registered_outcomes;

    let driver = snapshot
        .npcs
        .iter()
        .find(|npc| npc.license_plate == plate)
        .expect("the located driver");

    client
        .trigger_traffic_accident(&driver.user, &snapshot.public_ip, &snapshot.public_ip)
        .await
        .unwrap();

    let after_snapshot = client.network_state().await.unwrap();
    let cooldown_script = format!(
        "traffic = include_lib(\"/lib/libtrafficnet.so\"); print traffic.camera_link_system; print traffic.locate_vehicle({plate:?}, {password:?})"
    );
    let cooldown_outcomes = compare_in_snapshot(
        &client,
        &user,
        &after_snapshot,
        &[build_police_script("cooldown", &cooldown_script)],
    )
    .await;

    assert_success(&cooldown_outcomes);
    police_outcomes.extend(cooldown_outcomes);
    client.reset_traffic_cooldown().await.unwrap();

    let expired_snapshot = client.network_state().await.unwrap();
    let cameras_off_script = format!(
        "traffic = include_lib(\"/lib/libtrafficnet.so\"); wait(1.1); print traffic.camera_link_system; print traffic.locate_vehicle({plate:?}, {password:?})"
    );
    let cameras_off_outcomes = compare_with_wait_clock(
        &client,
        &user,
        &expired_snapshot,
        &[build_police_script("cameras_off", &cameras_off_script)],
    )
    .await;

    assert_success(&cameras_off_outcomes);
    police_outcomes.extend(cameras_off_outcomes);
    assert!(
        police_outcomes.iter().all(|outcome| {
            let output = outcome.output.as_deref().unwrap_or_default();

            !output.contains("not registered on any police network")
                && !output.contains("remote login failed")
        }),
        "a program did not run on a police computer: {police_outcomes:?}"
    );

    client
        .disable_network(&snapshot.public_ip, true)
        .await
        .unwrap();

    let disabled_snapshot = client.network_state().await.unwrap();
    let offline_script = format!(
        "traffic = include_lib(\"/lib/libtrafficnet.so\"); print traffic.get_credentials_info; print traffic.camera_link_system; print traffic.locate_vehicle({plate:?}, {password:?})"
    );

    assert_success(
        &compare_in_snapshot(&client, &user, &disabled_snapshot, &[offline_script]).await,
    );
    client.shutdown();
}
