use greyhack_behaviour::{
    MissionKind, NetworkKind, ServiceId, derive_kind_for_ip, draw_group_for_mission,
    select_mission_for_group,
};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_missions::build_mission_json;
use greyhack_world_player::MissionFailure;

use crate::support::missions::{
    LISTED_MISSION_KINDS, create_mission_world, create_mission_world_at, mission_file_names,
    network_files, shop_address,
};

#[tokio::test]
async fn should_give_the_networks_of_a_procedural_mission_its_files() {
    for index in 0..1 {
        let (world, group) = create_mission_world(MissionKind::Procedural, index).await;
        let mut text_file_count = 0;

        for address in &group {
            text_file_count += network_files(&world, address)
                .await
                .iter()
                .filter(|(path, content)| {
                    path.starts_with("/home/")
                        && !content.is_empty()
                        && (std::path::Path::new(path)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
                            || std::path::Path::new(path)
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
                            || std::path::Path::new(path)
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")))
                })
                .count();
        }

        assert!(text_file_count > 0, "mission {index} left no files");
    }
}

#[tokio::test]
async fn should_generate_the_same_world_twice() {
    let (first_world, group) = create_mission_world(MissionKind::PoliceProcedural, 1).await;
    let (second_world, _) = create_mission_world(MissionKind::PoliceProcedural, 1).await;

    for address in &group {
        assert_eq!(
            network_files(&first_world, address).await,
            network_files(&second_world, address).await
        );
    }
}

#[tokio::test]
async fn should_mail_the_contract_of_an_accepted_mission() {
    let player = PlayerOptions {
        mail_address: Some("player@mail.test".to_owned()),
        mail_password: Some("secret".to_owned()),
        ..PlayerOptions::default()
    };
    let world = World::from_seed("accepting", &player).await.unwrap();
    let shop = shop_address(&world, NetworkKind::HackShop);
    let supermarket = shop_address(&world, NetworkKind::Supermarket);

    for address in [&shop, &supermarket] {
        world.begin().await.unwrap();
        world
            .modules
            .creation
            .network_generation
            .router_or_generate(address)
            .await
            .unwrap();
        world.commit().await.unwrap();
    }

    assert!(
        world
            .modules
            .player
            .mission_offers
            .accept_procedural_mission("8.8.8.8")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        world
            .modules
            .player
            .mission_offers
            .accept_procedural_mission(&supermarket)
            .await
            .unwrap(),
        Some(Err(MissionFailure::NonMissionShop))
    );

    world.begin().await.unwrap();

    let accepted_mission = world
        .modules
        .player
        .mission_offers
        .accept_procedural_mission(&shop)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    world.commit().await.unwrap();

    assert_eq!(
        select_mission_for_group(&world.handle.world_seed(), &accepted_mission.group)
            .map(|(kind, _)| kind),
        Some(MissionKind::Procedural)
    );
    assert!(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&accepted_mission.group[0])
            .await
            .unwrap()
            .is_some()
    );

    let mails = world
        .modules
        .npcs
        .mail
        .refresh_mail("player@mail.test")
        .await
        .unwrap()
        .unwrap();
    let contract = mails
        .iter()
        .find(|mail| mail.subject == "Mission Contract")
        .expect("the contract");

    assert!(contract.body.contains(&accepted_mission.group[0]));
}

#[tokio::test]
async fn should_refuse_a_mission_without_a_mail_account() {
    let player = PlayerOptions {
        mail_address: None,
        mail_password: None,
        ..PlayerOptions::default()
    };
    let world = World::from_seed("accepting", &player).await.unwrap();
    let shop = shop_address(&world, NetworkKind::Police);

    world.begin().await.unwrap();
    world
        .modules
        .creation
        .network_generation
        .router_or_generate(&shop)
        .await
        .unwrap();
    world.commit().await.unwrap();

    assert_eq!(
        world
            .modules
            .player
            .mission_offers
            .accept_procedural_mission(&shop)
            .await
            .unwrap(),
        Some(Err(MissionFailure::NoMailAccount))
    );
}

#[tokio::test]
async fn should_give_the_networks_of_every_kind_of_mission_its_files() {
    for kind in LISTED_MISSION_KINDS {
        for index in 0..kind.count().min(2) {
            let (world, group) = create_mission_world(kind, index).await;
            let mission =
                build_mission_json(&world.handle.world_seed(), &group, kind, index).unwrap();

            let parts = mission["parts"].as_array().unwrap().len();

            for (network, address) in group.iter().enumerate().take(parts) {
                let (home_names, _) = mission_file_names(&mission, network);
                let present_names: Vec<String> = network_files(&world, address)
                    .await
                    .into_iter()
                    .map(|(path, _)| path.rsplit('/').next().unwrap_or_default().to_owned())
                    .collect();

                for name in home_names {
                    assert!(
                        present_names.contains(&name),
                        "{name} of network {network} of mission {index} of {}",
                        kind.name()
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn should_forward_the_services_of_a_zero_day_mission_from_their_own_ports() {
    let (world, group) = create_mission_world(MissionKind::ZeroDay, 0).await;
    let mission =
        build_mission_json(&world.handle.world_seed(), &group, MissionKind::ZeroDay, 0).unwrap();
    let mut checked_count = 0;

    for (network, part) in mission["parts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .skip(1)
    {
        let router = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&group[network])
            .await
            .unwrap()
            .unwrap();
        let forwards = world
            .modules
            .core
            .networks
            .router_config
            .list_port_forwards(router.id)
            .await
            .unwrap();

        for item in part
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|computer| computer["items"].as_array().unwrap())
            .filter(|item| item["type"] == 4)
        {
            let service = ServiceId::from_code(item["service"].as_i64().unwrap()).unwrap();

            assert!(
                forwards
                    .iter()
                    .any(|forward| forward.number == service.default_port()
                        && forward.port.service == service),
                "{service:?} of network {network}"
            );

            checked_count += 1;
        }
    }

    assert!(checked_count > 0);
}

#[tokio::test]
async fn should_give_the_main_router_the_firewall_rules_of_the_mission() {
    let (world, group) = create_mission_world(MissionKind::Secret, 4).await;
    let router = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&group[1])
        .await
        .unwrap()
        .unwrap();
    let rules = world
        .modules
        .core
        .networks
        .router_config
        .list_firewall_rules(router.id)
        .await
        .unwrap();
    let forwards = world
        .modules
        .core
        .networks
        .router_config
        .list_port_forwards(router.id)
        .await
        .unwrap();

    assert_eq!(rules[0].port, Some(80));
    assert!(rules[0].allow);
    assert!(
        rules
            .iter()
            .any(|rule| rule.port == Some(22) && !rule.allow)
    );
    assert!(
        rules
            .iter()
            .any(|rule| rule.source.as_deref() == Some(group[2].as_str()))
    );

    for forward in forwards
        .iter()
        .filter(|forward| forward.lan_ip != router.local_ip)
    {
        assert!(rules.iter().any(|rule| rule.allow
            && rule.port == Some(forward.number)
            && rule.destination.as_deref() == Some(forward.lan_ip.as_str())));
    }
}

#[tokio::test]
async fn should_leave_the_main_router_of_other_missions_without_rules() {
    let (world, group) = create_mission_world(MissionKind::Grey, 0).await;

    for address in &group {
        let router = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(address)
            .await
            .unwrap()
            .unwrap();

        assert!(
            world
                .modules
                .core
                .networks
                .router_config
                .list_firewall_rules(router.id)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

/// Mission web items have no text id, so Grey Hack replaces the service's empty website with the item's text.
#[tokio::test]
async fn should_replace_the_empty_website_of_a_mission_service_by_the_web_item() {
    let (world, group) = create_mission_world(MissionKind::Secret, 2).await;
    let files = network_files(&world, &group[1]).await;
    let party = greyhack_world_assets::content_file("PartyMission");

    assert!(
        files
            .iter()
            .any(|(path, content)| path == "/Public/htdocs/website.html" && content == party)
    );
    assert!(
        !files
            .iter()
            .any(|(path, content)| path == "/Public/htdocs/website.html" && content.is_empty())
    );
}

/// Grey Hack configures a computer's services before adding its mission files (`Router.GeneraLanPc`, `Router.PostGenMission`).
#[tokio::test]
async fn should_add_the_files_of_a_mission_after_the_services_of_its_computers() {
    let (world, group) = create_mission_world(MissionKind::Secret, 9).await;
    let service_files = network_files(&world, &group[1]).await;
    let project = network_files(&world, &group[2]).await;
    let repod = service_files
        .iter()
        .find(|(path, _)| path == "/server/conf/repod.conf")
        .expect("the mission's repod.conf");

    assert!(
        service_files
            .iter()
            .any(|(path, _)| path == "/server/DungeonSeeker")
    );
    assert!(
        project
            .iter()
            .any(|(path, _)| path == "/server/Project.pdf")
    );
    assert!(!repod.1.contains("helloworld"));
}

/// Grey Hack calls `Router.PostGenMission` after `Router.PostGenComputer` (`Router.GeneraLanPc`).
#[tokio::test]
async fn should_put_a_zero_day_missions_repository_config_over_the_hackshops() {
    let probe = World::from_seed("procedural missions", &PlayerOptions::default())
        .await
        .unwrap();
    let seed = probe.handle.world_seed();
    let start = (0..1_000)
        .find(|start| {
            draw_group_for_mission(&seed, MissionKind::ZeroDay, 0, *start)
                .is_some_and(|group| derive_kind_for_ip(&seed, &group[2]) == NetworkKind::HackShop)
        })
        .expect("a zero-day group whose third network is a HackShop");
    let (world, group) = create_mission_world_at(MissionKind::ZeroDay, 0, start).await;
    let address = &group[2];

    assert_eq!(
        derive_kind_for_ip(&world.handle.world_seed(), address),
        NetworkKind::HackShop
    );

    let files = network_files(&world, address).await;
    let configs: Vec<serde_json::Value> = files
        .iter()
        .filter(|(path, _)| path == "/server/conf/repod.conf")
        .map(|(_, content)| serde_json::from_str(content).unwrap())
        .collect();
    let config = configs
        .iter()
        .find(|config| config["path_repo"] == "/etc")
        .expect("the mission's repod.conf");
    let sources: Vec<&str> = config["repo_sources"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(config["path_repo"], "/etc");
    assert_eq!(sources, ["decipher", "scanlib", "scanrouter"]);
}
