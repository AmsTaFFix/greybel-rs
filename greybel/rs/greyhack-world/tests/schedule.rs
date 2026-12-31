use greyhack_behaviour::{
    FileData, FirewallRule, PermissionSet, ServiceId, calculate_library_check_seconds,
};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{MinerHardware, NodeDraft};
use greyhack_world_creation::{ComputerOptions, NetworkOptions};
use greyhack_world_economy::MineJobFailure;
use greyhack_world_intrusion::SnifferPacket;

use crate::support::schedule::{create_mining_world, scheduled_routines};
use crate::support::{
    drain_work_completions, ended_work_ids, read_computer, read_computers, read_router, save_copy,
};

#[tokio::test]
async fn should_run_no_more_due_work_than_the_budget() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let now = world.handle.time_seconds();

    for _ in 0..3 {
        world
            .modules
            .services
            .restart_routine
            .schedule(now, player, ServiceId::Ssh)
            .await
            .unwrap();
    }

    assert_eq!(
        world
            .modules
            .routines
            .run_due_routines(2)
            .await
            .unwrap()
            .routines
            .len(),
        2
    );
    assert_eq!(scheduled_routines(&world).await.len(), 1);
    assert_eq!(
        world
            .modules
            .routines
            .run_due_routines(2)
            .await
            .unwrap()
            .routines
            .len(),
        1
    );
    assert!(scheduled_routines(&world).await.is_empty());
}

#[tokio::test]
async fn should_run_due_work_by_time_then_id() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let now = world.handle.time_seconds();

    world
        .modules
        .services
        .restart_routine
        .schedule(now, player, ServiceId::Ftp)
        .await
        .unwrap();
    world
        .modules
        .services
        .restart_routine
        .schedule(now - 1, player, ServiceId::Http)
        .await
        .unwrap();
    world
        .modules
        .services
        .restart_routine
        .schedule(now, player, ServiceId::Ssh)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .routines
            .run_due_routines(3)
            .await
            .unwrap()
            .routines,
        [
            "services.service_restart",
            "services.service_restart",
            "services.service_restart"
        ]
    );
}

#[tokio::test]
async fn should_run_one_coin_round_per_cycle() {
    let (mut world, coin) = create_mining_world().await;
    let player = world.handle.player();
    let alice_job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "alice", player)
        .await
        .unwrap()
        .unwrap();
    let bob_job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "bob", player)
        .await
        .unwrap()
        .unwrap();
    let report = world.tick(0).await.unwrap();
    let ended_work = ended_work_ids(&mut world);

    assert_eq!(report.routines, ["economy.coin_round"]);
    assert!(
        ended_work.contains(&alice_job) != ended_work.contains(&bob_job),
        "one job wins"
    );
    assert_eq!(
        world
            .modules
            .economy
            .mine_jobs
            .mine_jobs()
            .await
            .unwrap()
            .len(),
        1
    );

    let other_job = if ended_work.contains(&alice_job) {
        bob_job
    } else {
        alice_job
    };

    world.tick(3_599).await.unwrap();

    assert!(ended_work_ids(&mut world).is_empty());

    world.tick(1).await.unwrap();

    assert!(ended_work_ids(&mut world).contains(&other_job));
    assert!(
        world
            .modules
            .economy
            .mine_jobs
            .mine_jobs()
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        scheduled_routines(&world).await.is_empty(),
        "a coin without jobs has no round"
    );
}

#[tokio::test]
async fn should_cancel_the_work_of_a_removed_network() {
    let (mut world, coin) = create_mining_world().await;
    let router_id = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions::default())
        .await
        .unwrap();
    let address = read_router(&world, router_id).await.public_ip;
    let other_computer = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router_id, &ComputerOptions::default())
        .await
        .unwrap()
        .unwrap();
    let job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "alice", other_computer)
        .await
        .unwrap()
        .unwrap();
    let restart = world
        .modules
        .services
        .restart_routine
        .schedule(
            world.handle.time_seconds() + 600,
            other_computer,
            ServiceId::Ssh,
        )
        .await
        .unwrap();

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_network(&address)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .economy
            .mine_jobs
            .mine_jobs()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        scheduled_routines(&world).await.len(),
        1,
        "only the coin's round"
    );

    let ended_work = ended_work_ids(&mut world);

    assert!(ended_work.contains(&job), "{ended_work:?}");
    assert!(
        ended_work.contains(&greyhack_world_effects::WorkId::from(restart)),
        "{ended_work:?}"
    );
}

#[tokio::test]
async fn should_switch_an_npc_at_work_block_boundaries() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let now = world.handle.time_seconds();
    let npc = world
        .modules
        .npcs
        .npcs
        .add_npc(player, "root", "Ann", now + 10)
        .await
        .unwrap()
        .unwrap();

    assert!(world.tick(10).await.unwrap().npc_events.is_empty());

    let next_due_time = world
        .modules
        .routines
        .scheduled_routines()
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.key == "npcs.switch" && entry.data() == Some(&npc))
        .unwrap()
        .at;

    assert!(next_due_time > now + 10);

    let report = world
        .tick(next_due_time - world.handle.time_seconds())
        .await
        .unwrap();

    assert_eq!(report.npc_events.len(), 1);
    assert!(
        world
            .modules
            .core
            .computers
            .users
            .list_sessions(player)
            .await
            .unwrap()
            .contains(&"root".to_owned())
    );
    assert!(
        world
            .modules
            .npcs
            .npcs
            .npc(npc)
            .await
            .unwrap()
            .unwrap()
            .online
    );

    let next_due_time = world
        .modules
        .routines
        .scheduled_routines()
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.key == "npcs.switch" && entry.data() == Some(&npc))
        .unwrap()
        .at;

    assert_eq!(
        world
            .tick(next_due_time - world.handle.time_seconds())
            .await
            .unwrap()
            .npc_events
            .len(),
        1
    );
    assert!(
        !world
            .modules
            .npcs
            .npcs
            .npc(npc)
            .await
            .unwrap()
            .unwrap()
            .online
    );
}

#[tokio::test]
async fn should_keep_npcs_offline_through_the_weekend() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    world.modules.routines.set_date("08/Jan/2000 - 06:00");

    let player = world.handle.player();
    let now = world.handle.time_seconds();
    let npc = world
        .modules
        .npcs
        .npcs
        .add_npc(player, "root", "Ann", now)
        .await
        .unwrap()
        .unwrap();

    assert!(world.tick(0).await.unwrap().npc_events.is_empty());
    assert!(
        !world
            .modules
            .npcs
            .npcs
            .npc(npc)
            .await
            .unwrap()
            .unwrap()
            .online
    );

    let next_due_time = world
        .modules
        .routines
        .scheduled_routines()
        .await
        .unwrap()
        .into_iter()
        .find(|entry| entry.key == "npcs.switch" && entry.data() == Some(&npc))
        .unwrap()
        .at;

    assert!(
        next_due_time >= now + 2 * 86_400,
        "no work starts before Monday"
    );
    assert!(world.tick(2 * 86_400).await.unwrap().npc_events.is_empty());
}

#[tokio::test]
async fn should_restore_the_network_when_its_admin_enters_work() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router_id = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            computers: Some(3),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let mut npc_computer = None;

    for candidate in read_computers(&world).await {
        if candidate.router == Some(router_id)
            && !world
                .modules
                .npcs
                .npcs
                .npcs_on(candidate.id)
                .await
                .unwrap()
                .is_empty()
        {
            npc_computer = Some(candidate);
            break;
        }
    }

    let computer_id = npc_computer.expect("a generated NPC computer").id;
    let npc = world.modules.npcs.npcs.npcs_on(computer_id).await.unwrap()[0].clone();
    let original_password = world
        .modules
        .core
        .computers
        .users
        .find_user(computer_id, &npc.user)
        .await
        .unwrap()
        .unwrap()
        .password;
    let original_rules = world
        .modules
        .core
        .networks
        .router_config
        .list_firewall_rules(router_id)
        .await
        .unwrap();
    let mut router_data = read_router(&world, router_id).await;

    world
        .modules
        .core
        .networks
        .router_config
        .clear_firewall(router_id)
        .await
        .unwrap();
    world
        .modules
        .core
        .networks
        .router_config
        .add_firewall_rule(
            router_id,
            &FirewallRule {
                allow: false,
                port: None,
                source: None,
                destination: None,
            },
        )
        .await
        .unwrap();
    router_data.firewall_active = false;
    world
        .modules
        .core
        .networks
        .routers
        .save_router(&router_data)
        .await
        .unwrap();
    world
        .modules
        .core
        .computers
        .users
        .set_password(computer_id, &npc.user, "hacked")
        .await
        .unwrap();
    assert!(
        world
            .modules
            .services
            .installer
            .install_service(router_id.computer(), ServiceId::Ssh, "1.0.0")
            .await
            .unwrap()
    );

    // A missing /lib is one of the game's ShouldRestore triggers (`RedGlobal.ShouldRestore`).
    let lib = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer_id, "/lib", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&lib)
        .await
        .unwrap();

    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer_id, &format!("/home/{}", npc.user), false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home_folder,
            &NodeDraft::new_file(
                "hacked.txt",
                &npc.user,
                PermissionSet::from_folder_flag(false),
                FileData::from_text("hacked"),
            ),
        )
        .await
        .unwrap();

    let mut log = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer_id, "/var/system.log", false)
        .await
        .unwrap()
        .expect("the generated system log");

    log.data_mut().unwrap().content = "keep this log".to_owned();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&log)
        .await
        .unwrap();

    let mut is_restored = false;

    for _ in 0..200 {
        let now = world.handle.time_seconds();
        let Some(next_due_time) = world.modules.routines.next_due_time().await.unwrap() else {
            break;
        };

        world.tick(next_due_time.saturating_sub(now)).await.unwrap();

        let password_restored = world
            .modules
            .core
            .computers
            .users
            .find_user(computer_id, &npc.user)
            .await
            .unwrap()
            .is_some_and(|user| user.password == original_password);

        if password_restored
            && world
                .modules
                .core
                .networks
                .router_config
                .list_firewall_rules(router_id)
                .await
                .unwrap()
                == original_rules
        {
            is_restored = true;
            break;
        }
    }

    assert!(is_restored, "an administrator entered a work block");
    assert!(read_router(&world, router_id).await.firewall_active);
    // Only the configuration page stays on the read_router (`RouterConfigOS.RestorePorts`).
    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .list_ports(router_id.computer())
            .await
            .unwrap()
            .iter()
            .all(|port| port.service == ServiceId::Http)
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(
                computer_id,
                &format!("/home/{}/hacked.txt", npc.user),
                false
            )
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .read_content(computer_id, "/var/system.log", false)
            .await
            .unwrap()
            .unwrap(),
        "keep this log"
    );
}

#[tokio::test]
async fn should_fail_the_work_of_a_deleted_coin() {
    let (world, coin) = create_mining_world().await;
    let player = world.handle.player();
    let job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "alice", player)
        .await
        .unwrap()
        .unwrap();

    let is_deleted = world
        .modules
        .economy
        .mine_jobs
        .delete_coin("Ether")
        .await
        .unwrap();

    let ended_work = drain_work_completions(&world);

    assert!(is_deleted);
    assert!(scheduled_routines(&world).await.is_empty());

    let work_end = ended_work
        .into_iter()
        .find(|work_end| work_end.id == job)
        .unwrap();

    assert_eq!(
        work_end.take::<Result<(), MineJobFailure>>(),
        Ok(Err(MineJobFailure::MissingCoin))
    );
}

#[tokio::test]
async fn should_fail_the_jobs_of_a_deleted_subwallet() {
    let (world, coin) = create_mining_world().await;
    let player = world.handle.player();
    let job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "alice", player)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .economy
        .mine_jobs
        .delete_subwallet(coin, "alice")
        .await
        .unwrap();

    let ended_work = drain_work_completions(&world);

    assert_eq!(ended_work.len(), 1);
    assert_eq!(ended_work[0].id, job);
    assert_eq!(
        ended_work
            .into_iter()
            .next()
            .unwrap()
            .take::<Result<(), MineJobFailure>>(),
        Ok(Err(MineJobFailure::MissingSubwallet))
    );
}

#[tokio::test]
async fn should_end_a_winning_job_done() {
    let (world, coin) = create_mining_world().await;
    let player = world.handle.player();
    let job = world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin, "alice", player)
        .await
        .unwrap()
        .unwrap();

    world.tick(0).await.unwrap();

    let work_end = drain_work_completions(&world)
        .into_iter()
        .find(|work_end| work_end.id == job)
        .unwrap();

    assert_eq!(work_end.take::<Result<(), MineJobFailure>>(), Ok(Ok(())));
}

#[tokio::test]
async fn should_remove_the_npcs_of_a_removed_network() {
    let mut world = World::new(&PlayerOptions::default()).await.unwrap();
    let router_id = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions::default())
        .await
        .unwrap();
    let address = read_router(&world, router_id).await.public_ip;
    let other_computer = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router_id, &ComputerOptions::default())
        .await
        .unwrap()
        .unwrap();
    let user = world
        .modules
        .core
        .computers
        .users
        .list_users(other_computer)
        .await
        .unwrap()[0]
        .name
        .clone();
    let now = world.handle.time_seconds();
    let npc = world
        .modules
        .npcs
        .npcs
        .add_npc(other_computer, &user, "Ann", now + 10)
        .await
        .unwrap()
        .unwrap();

    let database = save_copy(&mut world).await;
    let mut world = World::load(&database).await.unwrap();

    world
        .modules
        .economy
        .bank
        .remove_network(&address)
        .await
        .unwrap();

    let database = save_copy(&mut world).await;
    let world = World::load(&database).await.unwrap();

    assert!(world.modules.npcs.npcs.npc(npc).await.unwrap().is_none());
    assert!(scheduled_routines(&world).await.is_empty());
}

#[tokio::test]
async fn should_pass_the_time_scale_per_real_second_at_any_tick_rate() {
    for rate in [4, 14, 20] {
        let world = World::new(&PlayerOptions::default()).await.unwrap();
        let start_time = world.handle.time_seconds();

        world
            .modules
            .routines
            .advance_ticks(u64::from(rate) * 3, rate);

        assert_eq!(
            world.handle.time_seconds() - start_time,
            42,
            "at {rate} ticks a second"
        );
    }
}

#[tokio::test]
async fn should_carry_the_part_of_a_second_a_tick_passed() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let start_time = world.handle.time_seconds();

    world.modules.routines.advance_ticks(1, 4);

    let first_elapsed = world.handle.time_seconds() - start_time;

    world.modules.routines.advance_ticks(1, 4);

    assert_eq!(first_elapsed, 3);
    assert_eq!(world.handle.time_seconds() - start_time, 7);
}

#[tokio::test]
async fn should_forget_the_carry_when_the_date_is_set() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    world.modules.routines.advance_ticks(1, 4);
    world.modules.routines.set_date("04/Jan/2000 - 06:00");

    let start_time = world.handle.time_seconds();

    world.modules.routines.advance_ticks(1, 4);

    assert_eq!(world.handle.time_seconds() - start_time, 3);
}

#[tokio::test]
async fn should_run_the_due_routines_by_priority() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let now = world.handle.time_seconds();
    let user = PlayerOptions::default().user;

    world
        .modules
        .npcs
        .npcs
        .add_npc(player, &user, "npc", now)
        .await
        .unwrap()
        .unwrap();
    world
        .modules
        .services
        .restart_routine
        .schedule(now, player, ServiceId::Ssh)
        .await
        .unwrap();

    let report = world.modules.routines.run_due_routines(1).await.unwrap();

    assert_eq!(report.routines, ["services.service_restart"]);
}

#[tokio::test]
async fn should_raise_the_priority_of_a_late_routine() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let now = world.handle.time_seconds();
    let user = PlayerOptions::default().user;
    let _ = world
        .modules
        .npcs
        .npcs
        .add_npc(player, &user, "npc", now)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .routines
        .advance_clock(2 * greyhack_behaviour::TIME_SCALE);
    world
        .modules
        .services
        .restart_routine
        .schedule(world.handle.time_seconds(), player, ServiceId::Ssh)
        .await
        .unwrap();

    let report = world.modules.routines.run_due_routines(1).await.unwrap();

    assert_eq!(report.routines, ["npcs.switch"]);
}

#[tokio::test]
async fn should_draw_the_winning_machine_of_a_wallet_alike() {
    let (world, coin) = create_mining_world().await;
    let player = world.handle.player();
    let router = read_computer(&world, player).await.router.unwrap();
    let mut machines = Vec::new();

    for power in [1.0, 9.0] {
        let machine = world
            .modules
            .creation
            .network_generation
            .add_computer_to(
                router,
                &ComputerOptions {
                    miner_hardware: MinerHardware {
                        cpu_speed: 0.0,
                        cpu_cores: 0,
                        ram_model: 0,
                        gpu_hashrate: power,
                    },
                    ..ComputerOptions::default()
                },
            )
            .await
            .unwrap()
            .unwrap();

        machines.push(machine);
    }

    let mut jobs = [None, None];
    let mut win_counts = [0, 0];

    for _ in 0..200 {
        for (job, &machine) in jobs.iter_mut().zip(&machines) {
            if job.is_none() {
                *job = Some(
                    world
                        .modules
                        .economy
                        .mine_jobs
                        .schedule_mine_on(coin, "alice", machine)
                        .await
                        .unwrap()
                        .unwrap(),
                );
            }
        }

        world.tick(3_600).await.unwrap();

        for work_end in drain_work_completions(&world) {
            if let Some(index) = jobs.iter().position(|job| *job == Some(work_end.id)) {
                assert_eq!(work_end.take::<Result<(), MineJobFailure>>(), Ok(Ok(())));
                win_counts[index] += 1;
                jobs[index] = None;
            }
        }
    }

    assert_eq!(win_counts[0] + win_counts[1], 200);
    assert!((60..=140).contains(&win_counts[0]), "{win_counts:?}");
}

#[tokio::test]
async fn should_give_a_generated_network_npcs() {
    let world = World::generate(&greybel_test_support::world::create_world_options(7, 1))
        .await
        .unwrap();

    let switches = world
        .modules
        .routines
        .scheduled_routines()
        .await
        .unwrap()
        .iter()
        .filter(|routine| routine.key == "npcs.switch")
        .count();

    assert!((1..=3).contains(&switches), "{switches}");
}

#[tokio::test]
async fn should_capture_npc_credentials_only_for_a_social_engineering_login() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let router = read_computer(&world, player).await.router.unwrap();
    let server = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router, &ComputerOptions::default())
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .services
        .installer
        .install_service(server, ServiceId::Ssh, "1.0.0")
        .await
        .unwrap();

    let (user, password) = {
        let user = world
            .modules
            .core
            .computers
            .users
            .list_users(server)
            .await
            .unwrap()
            .into_iter()
            .find(|user| user.name != greyhack_behaviour::ROOT_USER)
            .expect("a user other than root");

        (user.name, user.password)
    };
    let now = world.handle.time_seconds();

    world
        .modules
        .npcs
        .npcs
        .add_npc(server, &user, "npc", now)
        .await
        .unwrap()
        .unwrap();

    let public_ip = crate::support::read_router(&world, router).await.public_ip;
    let local_ip = read_computer(&world, server).await.local_ip;
    let sniffer = world
        .modules
        .intrusion
        .sniffers
        .start_sniffer(server)
        .await
        .unwrap()
        .unwrap();

    world.tick(0).await.unwrap();
    assert!(
        drain_work_completions(&world)
            .into_iter()
            .all(|end| end.id != sniffer)
    );

    world
        .modules
        .npcs
        .schedules
        .process_social_engineering_attempt(server, &user)
        .await
        .unwrap();

    let capture = drain_work_completions(&world)
        .into_iter()
        .find(|end| end.id == sniffer)
        .expect("the sniffer captured");
    let packet = capture.take::<SnifferPacket>().expect("a sniffer packet");

    assert_eq!(packet.source, public_ip);
    assert_eq!(packet.destination, local_ip);
    assert_eq!(packet.protocol, "SSH");
    assert_eq!(packet.user, user);
    assert_eq!(packet.password, password);
}

#[tokio::test]
async fn should_keep_an_npc_logged_in_for_an_hour_after_a_social_engineering_login() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let router = read_computer(&world, player).await.router.unwrap();
    let server = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router, &ComputerOptions::default())
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .services
        .installer
        .install_service(server, ServiceId::Ssh, "1.0.0")
        .await
        .unwrap();

    let user = world
        .modules
        .core
        .computers
        .users
        .list_users(server)
        .await
        .unwrap()
        .into_iter()
        .find(|user| user.name != greyhack_behaviour::ROOT_USER)
        .expect("a user other than root")
        .name;

    world.modules.routines.set_date("02/Jan/2000 - 12:00");

    let now = world.handle.time_seconds();

    world
        .modules
        .npcs
        .npcs
        .add_npc(server, &user, "npc", now)
        .await
        .unwrap()
        .unwrap();
    world.tick(0).await.unwrap();

    let logged_in_before = world
        .modules
        .core
        .computers
        .users
        .list_sessions(server)
        .await
        .unwrap()
        .contains(&user);

    world
        .modules
        .npcs
        .schedules
        .process_social_engineering_attempt(server, &user)
        .await
        .unwrap();
    world.tick(0).await.unwrap();

    let logged_in_during = world
        .modules
        .core
        .computers
        .users
        .list_sessions(server)
        .await
        .unwrap()
        .contains(&user);

    world.tick(3_600).await.unwrap();

    let logged_in_after = world
        .modules
        .core
        .computers
        .users
        .list_sessions(server)
        .await
        .unwrap()
        .contains(&user);

    assert_eq!(
        (logged_in_before, logged_in_during, logged_in_after),
        (false, true, false)
    );
}

#[tokio::test]
async fn should_schedule_upkeep_and_the_library_check_in_a_new_world() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let routines = world.modules.routines.scheduled_routines().await.unwrap();
    let now = world.handle.time_seconds();

    assert!(scheduled_routines(&world).await.is_empty());
    assert_eq!(routines.len(), 2);
    assert!(routines.iter().any(|entry| {
        entry.key == "economy.daily_upkeep"
            && entry.at
                == (now / greyhack_behaviour::SECONDS_PER_DAY + 1)
                    * greyhack_behaviour::SECONDS_PER_DAY
    }));
    assert!(routines.iter().any(|entry| {
        entry.key == "libraries.version_check"
            && entry.at == now + calculate_library_check_seconds()
    }));
}
