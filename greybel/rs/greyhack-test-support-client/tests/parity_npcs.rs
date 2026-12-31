use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{Reward, SECONDS_PER_DAY, is_weekend, parse_date};
use greyhack_test_support_client::protocol::test_support::LanNodeKind;

use crate::support::game::{
    connect_test_client, create_ssh_network, join_fixture, join_network, setup_player,
};
use crate::support::intrinsics::build_world_from_snapshot;
use crate::support::metaxploit::{
    build_fixture_weakness, build_overflow_script, find_computer_library, find_router_library,
    resolve_fixture_reply_weakness,
};
use crate::support::parity::{compare_in_any_user, compare_in_snapshot, compare_with_label};
use crate::support::parity_npc_lateness::{
    Alarm, advance_clock, observe_game, observe_world, set_alarm,
};
use crate::support::remote::build_fixture_account;
use crate::support::steps::{Step, WorldChange, compare_step_execution};

#[tokio::test]
async fn should_match_intrinsics_for_a_super_admin_until_fired() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let address = network.public_ip.clone();
    let account = build_fixture_account(&network, "ssh", "ssh", false);

    join_fixture(&client, &network).await;
    client.promote_admin(&address).await.unwrap();

    let install_reply = client
        .install_fixture_library(
            &account.address,
            "libssh.so",
            [Reward::Shell, Reward::Computer, Reward::RandomFolder]
                .into_iter()
                .map(|reward| build_fixture_weakness(reward, &[], "guest", ""))
                .collect(),
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let library = find_computer_library(&snapshot, &account.address, "libssh.so");
    let scripts: Vec<String> = install_reply
        .weaknesses
        .iter()
        .map(|fixture| {
            let (zone, weakness) = resolve_fixture_reply_weakness(&library, fixture);

            build_overflow_script(
                "",
                Some((&account.address, account.port)),
                zone,
                weakness,
                "",
            )
        })
        .collect();

    assert_eq!(scripts.len(), 3);

    let intercepted_outcomes = compare_in_snapshot(&client, &user, &snapshot, &scripts).await;

    assert!(intercepted_outcomes.iter().any(|outcome| {
        outcome
            .output
            .as_deref()
            .is_some_and(|output| output.contains("attack intercepted by administrator"))
    }));

    let (zone, weakness) = resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let guest_homes = format!(
        "shell = mx.net_use(\"{}\", {}).dump_lib.overflow(\"{zone}\", \"{}\"); pc = shell.host_computer; for home in pc.File(\"/home\").get_folders; print [home.path, home.owner, home.group, home.permissions, pc.touch(home.path, \"x.src\")]; end for",
        account.address, account.port, weakness.unsec_value
    );

    compare_with_label(
        &client,
        &user,
        &snapshot,
        "super-admin-guest-home-permissions",
        &[guest_homes],
    )
    .await;

    let admin = snapshot.admin.as_ref().unwrap().user.clone();

    client.fire_npc(&address, &admin).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let fired_outcomes = compare_in_any_user(&client, &user, &snapshot, &scripts).await;

    assert!(fired_outcomes.iter().all(|outcome| {
        !outcome
            .output
            .as_deref()
            .is_some_and(|output| output.contains("intercepted"))
    }));
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_rented_servers_admin() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = client.spawn_network("RentServer").await.unwrap();
    let address = network.public_ip.clone();

    join_network(&client, &address).await;
    client.hire_rental_admin(&address).await.unwrap();

    let initial_snapshot = client.network_state().await.unwrap();

    assert!(initial_snapshot.rental_admin);

    let main_router_ip = initial_snapshot.nodes[0].local_ip.clone();
    let install_reply = client
        .install_fixture_library(
            &main_router_ip,
            "kernel_router.so",
            [Reward::Shell, Reward::Computer, Reward::RandomFolder]
                .into_iter()
                .map(|reward| build_fixture_weakness(reward, &[], "guest", ""))
                .collect(),
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let kernel = find_router_library(&snapshot, &main_router_ip);
    let scripts: Vec<String> = install_reply
        .weaknesses
        .iter()
        .map(|fixture| {
            let (zone, weakness) = resolve_fixture_reply_weakness(&kernel, fixture);

            build_overflow_script(
                "",
                Some((&main_router_ip, 0)),
                zone,
                weakness,
                &main_router_ip,
            )
        })
        .collect();

    assert_eq!(scripts.len(), 3);

    let outcomes = compare_in_snapshot(&client, &user, &snapshot, &scripts).await;

    assert!(outcomes.iter().any(|outcome| {
        outcome
            .output
            .as_deref()
            .is_some_and(|output| output.contains("attack intercepted by administrator"))
    }));
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_npc_lateness() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let address = network.public_ip.clone();
    let account = build_fixture_account(&network, "ssh", "ssh", true);
    let port = account.port;
    let root_password = account.root_password;

    join_network(&client, &address).await;
    client.freeze_clock().await.unwrap();

    let initial_snapshot = client.network_state().await.unwrap();
    let admin = initial_snapshot
        .admin
        .as_ref()
        .expect("the network administrator");
    let admin_user = admin.user.clone();
    let target_user = account.user;

    assert_ne!(target_user, admin_user);

    for (npc_user, is_network_disabled, strikes) in [
        (admin_user.clone(), true, 1),
        (target_user.clone(), false, 3),
    ] {
        for strike in 0..strikes {
            let before_snapshot = client.network_state().await.unwrap();
            let current_seconds = parse_date(&before_snapshot.current_date);
            let mut aligned_time =
                (current_seconds / SECONDS_PER_DAY + 1) * SECONDS_PER_DAY + 6 * 3_600;

            while is_weekend(aligned_time) || is_weekend(aligned_time + SECONDS_PER_DAY) {
                aligned_time += SECONDS_PER_DAY;
            }

            client
                .advance_clock(aligned_time - current_seconds)
                .await
                .unwrap();
            if is_network_disabled && strike == 0 {
                client.disable_network(&address, true).await.unwrap();
            }

            client
                .set_phone_alarm(&address, &npc_user, 0, 0, true)
                .await
                .unwrap();

            let snapshot = client.network_state().await.unwrap();
            let npc = snapshot
                .npcs
                .iter()
                .find(|npc| npc.user == npc_user)
                .expect("the NPC's lateness");
            let current_seconds = parse_date(&snapshot.current_date);
            let midnight = current_seconds / SECONDS_PER_DAY * SECONDS_PER_DAY;
            let mut work_start = midnight + npc.schedule_work1_start;

            while work_start <= current_seconds || is_weekend(work_start) {
                work_start += SECONDS_PER_DAY;
            }

            let wake_time = parse_date(
                npc.late_until
                    .as_deref()
                    .expect("the deleted alarm makes the NPC late"),
            );
            let script = format!(
                "print typeof(get_shell.connect_service(\"{address}\", {port}, \"root\", \"{root_password}\"))\nuser_input(\"\")\nprint typeof(get_shell.connect_service(\"{address}\", {port}, \"root\", \"{root_password}\"))\nuser_input(\"\")\nprint typeof(get_shell.connect_service(\"{address}\", {port}, \"root\", \"{root_password}\"))"
            );

            compare_step_execution(
                &client,
                &user,
                &snapshot,
                &script,
                &[
                    Step::new(
                        vec![WorldChange::AdvanceClock(work_start - current_seconds)],
                        "",
                    ),
                    Step::new(vec![WorldChange::AdvanceClock(wake_time - work_start)], ""),
                ],
            )
            .await;

            let after_snapshot = client.network_state().await.unwrap();
            let after_npc = after_snapshot
                .npcs
                .iter()
                .find(|npc| npc.user == npc_user)
                .expect("the NPC after their alarm");

            assert_eq!(after_npc.late_strikes, strike + 1);
        }
    }

    let snapshot = client.network_state().await.unwrap();
    let npc = snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == target_user)
        .expect("the fired NPC");

    assert_eq!(npc.late_strikes, 3);
    assert!(npc.is_fired);

    let (lan_ip, port, password) = snapshot
        .nodes
        .iter()
        .find_map(|node| {
            let LanNodeKind::Computer(computer) = &node.node else {
                return None;
            };
            let account = computer
                .users
                .iter()
                .find(|user| user.name == target_user)?;
            let port = computer
                .ports
                .iter()
                .find(|port| port.service == "ssh" && !port.is_closed)?;

            Some((node.local_ip.clone(), port.number, account.password.clone()))
        })
        .expect("the fired NPC's SSH account");
    let script = format!(
        "print get_shell.connect_service(\"{lan_ip}\", {port}, \"{target_user}\", \"{password}\")"
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_npc_lateness_when_the_alarm_changes_while_late() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let address = network.public_ip.clone();

    join_network(&client, &address).await;
    client.freeze_clock().await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let current_seconds = parse_date(&snapshot.current_date);
    // 06:00 is before every NPC's commute.
    let start = (current_seconds / SECONDS_PER_DAY + 1) * SECONDS_PER_DAY + 6 * 3_600;

    client.advance_clock(start - current_seconds).await.unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let admin = before_snapshot
        .admin
        .as_ref()
        .expect("the network administrator")
        .user
        .clone();
    let commute = before_snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == admin)
        .expect("the administrator's schedule")
        .schedule_work1_start
        - 1_800;
    let world = build_world_from_snapshot(&user, &before_snapshot);
    let before = observe_game(&before_snapshot, &admin);

    assert_eq!(observe_world(&world, &address, &admin), before);

    set_alarm(
        &client,
        &world,
        &address,
        &admin,
        &Alarm {
            hour: 0,
            minute: 0,
            is_deleted: true,
        },
    )
    .await;

    let late = observe_game(&client.network_state().await.unwrap(), &admin);
    let late_until = late
        .late_until
        .expect("the deleted alarm makes the NPC late");
    let late_from = late_until / SECONDS_PER_DAY * SECONDS_PER_DAY + commute;

    assert_eq!(late_until, late_from + 3 * 3_600);
    assert_eq!(observe_world(&world, &address, &admin), late);

    advance_clock(&client, &world, late_from + 600 - start).await;
    set_alarm(
        &client,
        &world,
        &address,
        &admin,
        &Alarm {
            hour: 0,
            minute: 0,
            is_deleted: false,
        },
    )
    .await;

    let game_after = observe_game(&client.network_state().await.unwrap(), &admin);

    assert_eq!(game_after.late_until, Some(late_until));
    assert!(game_after.is_alarm_modified && !game_after.is_alarm_deleted);
    assert_eq!(observe_world(&world, &address, &admin), game_after);

    advance_clock(&client, &world, late_until - late_from - 600).await;

    let reset = observe_game(&client.network_state().await.unwrap(), &admin);

    assert_eq!(reset.late_until, None);
    assert_eq!(reset.late_strikes, before.late_strikes + 1);
    assert!(!reset.is_alarm_modified);
    assert_eq!(observe_world(&world, &address, &admin), reset);
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_forced_admin_login() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let address = network.public_ip.clone();
    let account = build_fixture_account(&network, "ssh", "ssh", true);
    let port = account.port;

    let before_snapshot = join_fixture(&client, &network).await;
    let admin = before_snapshot
        .admin
        .as_ref()
        .expect("the network's administrator");
    let schedule = before_snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == admin.user)
        .expect("the administrator's schedule");
    // Two four-hour work blocks can span a day, so choose the midpoint of the off-shift interval.
    let off_start = schedule.schedule_work2_start + 4 * 3_600;
    let off_end = schedule.schedule_work1_start + 24 * 3_600;
    let off_midpoint = u64::midpoint(off_start, off_end) % 86_400;
    let current_seconds = greyhack_behaviour::parse_date(&before_snapshot.current_date) % 86_400;

    client
        .advance_clock((off_midpoint + 86_400 - current_seconds) % 86_400)
        .await
        .unwrap();
    client.force_admin_login(&address).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    // The fixture's forwarded SSH computer is reachable from outside.
    let ip = snapshot.public_ip.clone();
    let script = format!(
        r#"mx = include_lib("/lib/metaxploit.so")
active = function()
  return mx.net_use("{ip}", {port}).is_root_active_user
end function
print "forced " + active
user_input("")
print "half an hour later " + active
user_input("")
print "an hour later " + active"#
    );
    let outcome = compare_step_execution(
        &client,
        &user,
        &snapshot,
        &script,
        &[
            Step::new(vec![WorldChange::AdvanceClock(1_800)], ""),
            Step::new(vec![WorldChange::AdvanceClock(1_801)], ""),
        ],
    )
    .await;

    assert_eq!(
        outcome.output.as_deref(),
        Some("forced 1\nhalf an hour later 1\nan hour later 0"),
        "{outcome:?}"
    );
    client.shutdown();
}
