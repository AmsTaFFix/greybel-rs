use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{MissionKind, WorldSeed, select_mission_for_group};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_missions::build_mission_json;
use serde_json::Value;

use crate::support::game::{connect_test_client, setup_player};
use crate::support::parity_missions::{
    GENERATED_COUNTS, KINDS, ObservedFile, collect_mission_files, collect_mission_websites,
    collect_simulated_files, collect_zero_day_services, count_mission_rules, find_mission_files,
    use_game_word_lists,
};

#[tokio::test]
async fn should_build_the_missions_the_game_builds() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    use_game_word_lists(&client).await;
    setup_player(&client).await;

    let secret = client.network_state().await.unwrap().world_secret.to_vec();
    let seed = WorldSeed::new(secret);

    for kind in KINDS {
        for index in 0..kind.count() {
            let reply = client.generate_mission(kind.name(), index).await.unwrap();
            let group: Vec<String> = reply.group.iter().map(ToString::to_string).collect();
            let game_mission_json: Value = serde_json::from_str(&reply.mission).unwrap();

            assert_eq!(select_mission_for_group(&seed, &group), Some((kind, index)));
            assert_eq!(
                build_mission_json(&seed, &group, kind, index),
                Some(game_mission_json),
                "mission {index} of {}",
                kind.name()
            );
        }
    }

    client.shutdown();
}

#[tokio::test]
async fn should_give_the_mission_networks_the_files_the_game_does() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    use_game_word_lists(&client).await;
    setup_player(&client).await;

    let secret = client.network_state().await.unwrap().world_secret.to_vec();

    for (kind, mission_index) in GENERATED_COUNTS {
        let reply = client
            .generate_mission(kind.name(), mission_index)
            .await
            .unwrap();
        let mission: Value = serde_json::from_str(&reply.mission).unwrap();
        let world = World::new(&PlayerOptions::default()).await.unwrap();

        world.set_world_secret(secret.clone());
        assert!(world.modules.routines.set_date(&reply.current_date));

        for (index, network) in reply.networks.iter().enumerate() {
            let wanted_files = collect_mission_files(&mission, index);
            let websites = collect_mission_websites(&mission, index);
            let game_found_files = find_mission_files(
                network
                    .computers
                    .iter()
                    .flat_map(|computer| computer.files.iter())
                    .filter(|file| !file.folder)
                    .map(|file| ObservedFile {
                        path: file.path.clone(),
                        owner: file.owner.clone(),
                        permissions: file.permissions.clone(),
                        content: file.content.clone(),
                        binary: file.binary,
                    }),
                &wanted_files,
                &websites,
            );

            world.begin().await.unwrap();
            world
                .modules
                .creation
                .network_generation
                .router_or_generate(&network.public_ip)
                .await
                .unwrap();
            world.commit().await.unwrap();

            let router = world
                .modules
                .core
                .networks
                .routers
                .find_router_at(&network.public_ip)
                .await
                .unwrap()
                .unwrap();
            let mut files = Vec::new();
            let computers = world
                .modules
                .core
                .networks
                .topology
                .list_devices(router.id)
                .await
                .unwrap();

            for computer in &computers {
                files.extend(collect_simulated_files(&world, *computer).await);
            }

            let simulated_found_files =
                find_mission_files(files.into_iter(), &wanted_files, &websites);

            // Network sizes differ because each side generates its own computers.
            assert_eq!(
                game_found_files,
                simulated_found_files,
                "network {index} of mission {mission_index} of {} ({} computers in the game, {} in the simulation)",
                kind.name(),
                network.computers.len(),
                computers.len() + 1
            );
        }
    }

    client.shutdown();
}

#[tokio::test]
async fn should_give_the_main_routers_the_rules_and_forwards_the_game_does() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    use_game_word_lists(&client).await;
    setup_player(&client).await;

    let secret = client.network_state().await.unwrap().world_secret.to_vec();

    for (kind, mission_index) in [(MissionKind::Secret, 4), (MissionKind::ZeroDay, 0)] {
        let reply = client
            .generate_mission(kind.name(), mission_index)
            .await
            .unwrap();
        let mission: Value = serde_json::from_str(&reply.mission).unwrap();
        let world = World::new(&PlayerOptions::default()).await.unwrap();

        world.set_world_secret(secret.clone());
        assert!(world.modules.routines.set_date(&reply.current_date));

        for (index, network) in reply.networks.iter().enumerate() {
            world.begin().await.unwrap();
            world
                .modules
                .creation
                .network_generation
                .router_or_generate(&network.public_ip)
                .await
                .unwrap();
            world.commit().await.unwrap();

            let router = world
                .modules
                .core
                .networks
                .routers
                .find_router_at(&network.public_ip)
                .await
                .unwrap()
                .unwrap();
            let simulated_rules: Vec<(String, String, String, String)> = world
                .modules
                .core
                .networks
                .router_config
                .list_firewall_rules(router.id)
                .await
                .unwrap()
                .into_iter()
                .map(|rule| {
                    let default_to_any =
                        |value: Option<String>| value.unwrap_or_else(|| "Any".to_owned());

                    (
                        if rule.allow { "ALLOW" } else { "DENY" }.to_owned(),
                        default_to_any(rule.port.map(|port| port.to_string())),
                        default_to_any(rule.source),
                        default_to_any(rule.destination),
                    )
                })
                .collect();
            let game_rules: Vec<(String, String, String, String)> = network
                .firewall_rules
                .iter()
                .map(|rule| {
                    (
                        rule.action.clone(),
                        rule.port.clone(),
                        rule.source.clone(),
                        rule.destination.clone(),
                    )
                })
                .collect();
            let mission_rules = count_mission_rules(&mission, index);

            assert!(game_rules.len() >= mission_rules);
            assert_eq!(
                simulated_rules[..mission_rules],
                game_rules[..mission_rules],
                "network {index} of mission {mission_index} of {}",
                kind.name()
            );

            // `ConfigMainFirewall` allows every forwarded port when the main router has rules.
            assert_eq!(simulated_rules.is_empty(), game_rules.is_empty());

            if kind != MissionKind::ZeroDay || index == 0 {
                continue;
            }

            for service in collect_zero_day_services(&mission, index) {
                let forwards: Vec<&_> = network
                    .ports
                    .iter()
                    .filter(|port| port.number == service.default_port())
                    .collect();

                assert_eq!(forwards.len(), 1, "{service:?} of network {index}");
            }
        }
    }

    client.shutdown();
}
