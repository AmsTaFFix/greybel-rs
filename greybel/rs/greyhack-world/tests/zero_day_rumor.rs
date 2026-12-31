use greyhack_behaviour::{CompanyAlign, FileKind, NetworkKind};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_creation::NetworkOptions;
use greyhack_world_creation::services::zero_day::RumorRequest;
use greyhack_world_libraries::{
    CREDENTIALS_IN_USE, DebugFailure, DebugPurchase, INCORRECT_OFFER_CREDENTIALS,
    OFFER_UNAVAILABLE, ONE_OFFER_PER_PLAYER, SALE_UNAVAILABLE, USED_OFFER_CREDENTIALS,
};

fn create_world() -> World {
    greybel_test_support::future::block_on(World::new(&PlayerOptions::default())).unwrap()
}

#[test]
fn should_bind_debug_credentials_to_the_first_buyer_and_expire_offers() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));

    let debug = &world.modules.libraries.debug;
    let player = debug.player_id();
    let credentials = greybel_test_support::future::block_on(debug.npc_password(&player)).unwrap();

    assert!(
        greybel_test_support::future::block_on(debug.add_offer_creds(
            &player,
            "",
            1000,
            &credentials.user,
            &credentials.password,
        ))
        .unwrap()
        .is_empty()
    );

    let offer = greybel_test_support::future::block_on(debug.best_offer_creds())
        .unwrap()
        .expect("the offer is available");

    assert_eq!(offer.price, 1000);

    let purchase_result = greybel_test_support::future::block_on(debug.buy_offer_creds(
        &offer.seller,
        offer.price,
        &player,
    ))
    .unwrap();

    assert!(matches!(purchase_result, DebugPurchase::Purchase(_)));

    let second_offer_result = greybel_test_support::future::block_on(debug.add_offer_creds(
        &format!("{player}-other"),
        "",
        1000,
        &credentials.user,
        &credentials.password,
    ))
    .unwrap();

    assert!(second_offer_result.contains("already been used"));

    assert!(world.modules.routines.set_date("01/Apr/2024 - 00:00"));
    assert!(
        greybel_test_support::future::block_on(debug.best_offer_creds())
            .unwrap()
            .is_none()
    );
}

#[test]
fn should_unlock_a_zero_day_zone_without_losing_library_zones() {
    let world = create_world();
    let computer = world.player();
    let path = "/lib/libssh.so";
    let node = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, path, false),
    )
    .unwrap()
    .expect("the player has libssh");
    let zone_count_before = greybel_test_support::future::block_on(
        world.modules.libraries.generator.full_library_of(&node),
    )
    .unwrap()
    .expect("libssh has a full library")
    .zones
    .len();

    assert!(
        greybel_test_support::future::block_on(
            world
                .modules
                .libraries
                .debug
                .unlock_debug_library(computer, path),
        )
        .unwrap()
    );

    let library = greybel_test_support::future::block_on(
        world.modules.libraries.generator.full_library_of(&node),
    )
    .unwrap()
    .unwrap();

    assert_eq!(library.zones.len(), zone_count_before + 1);
    assert!(library.zones.iter().any(|zone| !zone.weaknesses.is_empty()));
}

#[test]
fn should_create_the_chain_with_a_weak_aptclient_before_time_advances() {
    let world = create_world();
    let public_ip = greybel_test_support::future::block_on(
        world.modules.creation.zero_day.create_zero_day_chain(),
    )
    .unwrap()
    .expect("the zero-day chain is generated");
    let router = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&public_ip),
    )
    .unwrap()
    .expect("the chain has a router");
    let computers = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .computers
            .list_computers_in(router.network),
    )
    .unwrap();

    assert!(!computers.is_empty());

    let aptclient = computers.iter().find_map(|computer| {
        greybel_test_support::future::block_on(world.modules.core.files.lookup.find_file(
            computer.id,
            "/lib/aptclient.so",
            false,
        ))
        .unwrap()
    });

    assert!(aptclient.is_some(), "the chain has a weak aptclient");

    greybel_test_support::future::block_on(world.tick(20 * 86_400)).unwrap();
    assert!(
        greybel_test_support::future::block_on(world.modules.core.files.lookup.find_file(
            aptclient.unwrap().computer,
            "/lib/aptclient.so",
            false,
        ),)
        .unwrap()
        .is_some()
    );
}

#[test]
fn should_create_seeded_procedural_missions_deterministically() {
    let first_world = create_world();
    let second_world = create_world();
    let first_ip = greybel_test_support::future::block_on(
        first_world
            .modules
            .creation
            .zero_day
            .create_procedural_mission(42),
    )
    .unwrap();
    let second_ip = greybel_test_support::future::block_on(
        second_world
            .modules
            .creation
            .zero_day
            .create_procedural_mission(42),
    )
    .unwrap();

    assert_eq!(first_ip, second_ip);
    assert!(first_ip.is_some());
}

#[test]
fn should_read_a_mail_account_for_mission_fixtures() {
    let world = create_world();

    greybel_test_support::future::block_on(
        world
            .modules
            .npcs
            .mail
            .add_mail_account("neo@test.com", "matrix1"),
    )
    .unwrap();

    let account = greybel_test_support::future::block_on(
        world.modules.npcs.mail.mail_account("neo@test.com"),
    )
    .unwrap()
    .unwrap();

    assert_eq!(account.address, "neo@test.com");
    assert!(!account.password_hash.is_empty());
}

#[test]
fn should_open_close_and_reopen_the_lazy_neurobox_rumor() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));

    let zero_day = &world.modules.creation.zero_day;
    let debug = &world.modules.libraries.debug;
    let player = debug.player_id();

    assert!(
        greybel_test_support::future::block_on(zero_day.is_available_rumor(&player, true)).unwrap()
    );

    let rumor_ip = greybel_test_support::future::block_on(debug.rumor_ip()).unwrap();
    let router = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&rumor_ip),
    )
    .unwrap()
    .expect("the final rumor network exists");
    let network = greybel_test_support::future::block_on(
        world.modules.core.networks.find_network(router.network),
    )
    .unwrap()
    .unwrap();

    assert_eq!(network.kind, NetworkKind::Neurobox);

    let npcs =
        greybel_test_support::future::block_on(world.modules.npcs.npcs.npcs_in(router.network))
            .unwrap();
    let aligned_npcs: Vec<_> = npcs
        .iter()
        .filter(|npc| npc.company_align != CompanyAlign::None)
        .collect();

    assert!((1..=3).contains(&aligned_npcs.len()));
    assert!(npcs.len() >= 2);
    assert!(aligned_npcs.iter().all(|npc| {
        npc.day_zero_contact.is_some()
            && npcs.iter().any(|other_npc| {
                Some(other_npc.person) != Some(npc.person)
                    && other_npc.company_align == CompanyAlign::None
            })
    }));
    assert!(
        !greybel_test_support::future::block_on(zero_day.is_available_rumor(&player, true))
            .unwrap()
    );

    assert!(world.modules.routines.set_date("01/Mar/2024 - 00:00"));
    assert!(
        !greybel_test_support::future::block_on(zero_day.is_available_rumor(&player, false))
            .unwrap()
    );
    assert!(
        greybel_test_support::future::block_on(debug.rumor_ip())
            .unwrap()
            .is_empty()
    );
    assert!(
        greybel_test_support::future::block_on(
            world
                .modules
                .core
                .networks
                .routers
                .find_router_at(&rumor_ip)
        )
        .unwrap()
        .is_none()
    );

    let cleared_rumor = greybel_test_support::future::block_on(debug.rumor()).unwrap();

    assert!(cleared_rumor.npc_passwords.is_empty());
    assert!(cleared_rumor.requested_credentials.is_empty());
    assert!(cleared_rumor.offers.is_empty());

    // Closing the window does not clear the separately persisted per-player request timestamp.
    assert!(world.modules.routines.set_date("01/Apr/2024 - 00:00"));
    assert!(
        greybel_test_support::future::block_on(zero_day.is_available_rumor(&player, true)).unwrap()
    );
    assert!(
        !greybel_test_support::future::block_on(debug.rumor_ip())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn should_apply_the_strict_thirty_day_request_rule_per_player() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Aug/2024 - 00:00"));

    let debug = &world.modules.libraries.debug;

    assert!(greybel_test_support::future::block_on(debug.is_available_rumor("one", true)).unwrap());
    assert!(
        !greybel_test_support::future::block_on(debug.is_available_rumor("one", true)).unwrap()
    );
    assert!(greybel_test_support::future::block_on(debug.is_available_rumor("two", true)).unwrap());
    assert!(world.modules.routines.set_date("31/Aug/2024 - 00:00"));
    assert!(
        !greybel_test_support::future::block_on(debug.is_available_rumor("one", false)).unwrap()
    );
    assert!(world.modules.routines.set_date("01/Oct/2024 - 00:00"));
    assert!(greybel_test_support::future::block_on(debug.is_available_rumor("one", true)).unwrap());

    let players = greybel_test_support::future::block_on(debug.rumor())
        .unwrap()
        .players;

    assert_eq!(players["one"].login_attempts, 0);
    assert_eq!(players["one"].solo_attempts, 0);
}

#[test]
fn should_reuse_credentials_and_bind_them_to_the_first_player() {
    let world = create_world();
    let debug = &world.modules.libraries.debug;
    let player = debug.player_id();
    let first_credentials =
        greybel_test_support::future::block_on(debug.npc_password(&player)).unwrap();
    let second_credentials =
        greybel_test_support::future::block_on(debug.npc_password(&player)).unwrap();

    assert_eq!(first_credentials, second_credentials);
    assert!(first_credentials.user.chars().any(char::is_alphabetic));
    assert!(first_credentials.user.chars().any(char::is_numeric));
    assert!(!first_credentials.password.is_empty());

    assert_eq!(
        greybel_test_support::future::block_on(debug.login_debug_for_player(
            &player,
            &first_credentials.user,
            &first_credentials.password
        ))
        .unwrap(),
        Ok(())
    );
    assert_eq!(
        greybel_test_support::future::block_on(debug.login_debug_for_player(
            "another-player",
            &first_credentials.user,
            &first_credentials.password,
        ))
        .unwrap(),
        Err(DebugFailure::CredentialsInUse)
    );
    assert_eq!(
        greybel_test_support::future::block_on(debug.login_debug_for_player(
            "another-player",
            &first_credentials.user,
            &first_credentials.password,
        ))
        .unwrap(),
        Err(DebugFailure::CredentialsInUse)
    );

    let purchase_result =
        greybel_test_support::future::block_on(debug.buy_offer_creds("missing", 1, &player))
            .unwrap();

    assert!(matches!(purchase_result, DebugPurchase::Refusal(text) if text == OFFER_UNAVAILABLE));
    assert_eq!(
        CREDENTIALS_IN_USE,
        "Error: These credentials are being used by another person."
    );
}

#[test]
fn should_validate_order_and_sell_debug_offers() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Mar/2024 - 00:00"));

    let debug = &world.modules.libraries.debug;
    let player = debug.player_id();

    assert_eq!(
        greybel_test_support::future::block_on(
            debug.add_offer_creds(&player, "", 100, "npc", "pw")
        )
        .unwrap(),
        SALE_UNAVAILABLE
    );

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));
    assert_eq!(
        greybel_test_support::future::block_on(
            debug.add_offer_creds(&player, "", 100, "npc", "pw")
        )
        .unwrap(),
        INCORRECT_OFFER_CREDENTIALS
    );

    let credentials = greybel_test_support::future::block_on(debug.npc_password(&player)).unwrap();

    assert!(
        greybel_test_support::future::block_on(debug.add_offer_creds(
            &player,
            "",
            100,
            &credentials.user,
            &credentials.password,
        ))
        .unwrap()
        .is_empty()
    );

    let other_credentials =
        greybel_test_support::future::block_on(debug.npc_password("other")).unwrap();

    assert!(
        greybel_test_support::future::block_on(debug.add_offer_creds(
            "other",
            "",
            50,
            &other_credentials.user,
            &other_credentials.password,
        ))
        .unwrap()
        .is_empty()
    );
    assert_eq!(
        greybel_test_support::future::block_on(debug.add_offer_creds(
            &player,
            "",
            100,
            &credentials.user,
            &credentials.password,
        ))
        .unwrap(),
        ONE_OFFER_PER_PLAYER
    );
    assert_eq!(
        greybel_test_support::future::block_on(debug.best_offer_creds())
            .unwrap()
            .unwrap()
            .price,
        50
    );
    assert!(matches!(
        greybel_test_support::future::block_on(debug.buy_offer_creds("other", 100, &player)).unwrap(),
        DebugPurchase::Refusal(text) if text == OFFER_UNAVAILABLE
    ));
    assert!(matches!(
        greybel_test_support::future::block_on(debug.buy_offer_creds("other", 50, &player))
            .unwrap(),
        DebugPurchase::Purchase(_)
    ));
    assert_eq!(
        greybel_test_support::future::block_on(debug.add_offer_creds(
            "third",
            "",
            1,
            &other_credentials.user,
            &other_credentials.password,
        ))
        .unwrap(),
        USED_OFFER_CREDENTIALS
    );
    assert!(
        greybel_test_support::future::block_on(debug.best_offer_creds())
            .unwrap()
            .is_some()
    );
}

#[test]
fn should_mail_a_reachable_first_rumor_and_write_a_chat_with_the_real_state() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));

    let zero_day = &world.modules.creation.zero_day;
    let RumorRequest::Rumor(mission) =
        greybel_test_support::future::block_on(zero_day.request_zero_day_mission()).unwrap()
    else {
        panic!("the first rumor is available");
    };

    assert!(!mission.lan_ip.is_empty());

    let first_router = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&mission.public_ip),
    )
    .unwrap()
    .unwrap();
    let network = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .find_network(first_router.network),
    )
    .unwrap()
    .unwrap();

    assert!(
        [
            NetworkKind::Police,
            NetworkKind::University,
            NetworkKind::MobileShop
        ]
        .contains(&network.kind)
    );

    let source = greybel_test_support::future::block_on(
        world.modules.npcs.npcs.npcs_in(first_router.network),
    )
    .unwrap()
    .into_iter()
    .find(|npc| npc.rumor)
    .expect("one NPC carries the rumor");
    let final_ip =
        greybel_test_support::future::block_on(world.modules.libraries.debug.rumor_ip()).unwrap();
    let mail = greybel_test_support::future::block_on(
        world.modules.npcs.mail.mail_account("test@test.com"),
    )
    .unwrap()
    .unwrap();

    assert!(mail.inbox.iter().any(|email| {
        email.subject == "It seems that there are some rumors."
            && email.body.contains(&mission.public_ip)
            && email.body.contains(&mission.lan_ip)
    }));

    let home_folder =
        greybel_test_support::future::block_on(world.modules.core.files.lookup.find_folder(
            source.computer,
            &format!("/home/{}", source.user),
            false,
        ))
        .unwrap()
        .unwrap();
    let chat = greybel_test_support::future::block_on(
        world.modules.core.files.lookup.list_files(&home_folder),
    )
    .unwrap()
    .into_iter()
    .find_map(|file| {
        let data = file.data()?.clone();

        (data.kind == FileKind::ChatLog && data.content.contains("CONV_RUMOR_")).then_some(data)
    })
    .expect("the rumor NPC has a chat");
    let json: serde_json::Value = serde_json::from_str(&chat.content).unwrap();

    assert!(json["chatID"].as_str().unwrap().starts_with("CONV_RUMOR_"));
    assert_eq!(json["users"]["SEND"].as_str(), Some(source.user.as_str()));
    assert!(!json["idxNpcs"].as_object().unwrap().is_empty());

    let octets: Vec<_> = final_ip.split('.').collect();

    for value in json["idxPublicIPs"].as_object().unwrap().values() {
        let masked_octets: Vec<_> = value.as_str().unwrap().split('.').collect();

        assert_eq!(
            masked_octets.iter().filter(|part| **part == "XXX").count(),
            2
        );
        for (actual, masked_octet) in octets.iter().zip(masked_octets) {
            assert!(masked_octet == "XXX" || masked_octet == *actual);
        }
    }
}

#[test]
fn should_answer_only_an_aligned_zero_day_contact() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));

    let zero_day = &world.modules.creation.zero_day;

    assert!(
        greybel_test_support::future::block_on(zero_day.is_available_rumor("player", false))
            .unwrap()
    );

    let rumor_ip =
        greybel_test_support::future::block_on(world.modules.libraries.debug.rumor_ip()).unwrap();
    let router = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&rumor_ip),
    )
    .unwrap()
    .unwrap();
    let npc =
        greybel_test_support::future::block_on(world.modules.npcs.npcs.npcs_in(router.network))
            .unwrap()
            .into_iter()
            .find(|npc| npc.company_align != CompanyAlign::None)
            .unwrap();
    let contact_address = npc.day_zero_contact.clone().unwrap();
    let debug = &world.modules.libraries.debug;
    let wrong_align = if npc.company_align == CompanyAlign::Good {
        CompanyAlign::Bad
    } else {
        CompanyAlign::Good
    };
    let wrong_align_response = greybel_test_support::future::block_on(debug.respond_zero_day(
        &rumor_ip,
        &npc.user,
        &contact_address,
        wrong_align,
        &debug.player_id(),
    ))
    .unwrap()
    .unwrap();

    assert!(!wrong_align_response.contains("$USER"));

    let own_address =
        greybel_test_support::future::block_on(world.modules.npcs.mail.mail_address(npc.person))
            .unwrap()
            .unwrap();

    assert_eq!(
        greybel_test_support::future::block_on(debug.respond_zero_day(
            &rumor_ip,
            &npc.user,
            &own_address,
            npc.company_align,
            &debug.player_id(),
        ))
        .unwrap()
        .unwrap(),
        "Wait... is this message from my account? Who are you and how did you get in??"
    );

    let response = greybel_test_support::future::block_on(debug.respond_zero_day(
        &rumor_ip,
        &npc.user,
        &contact_address,
        npc.company_align,
        &debug.player_id(),
    ))
    .unwrap()
    .unwrap();
    let credentials =
        greybel_test_support::future::block_on(debug.npc_password(&debug.player_id())).unwrap();

    assert!(response.contains(&credentials.user));
    assert!(response.contains(&credentials.password));
}

#[test]
fn should_trigger_the_lazy_lifecycle_only_for_a_hackshop_visit() {
    let world = create_world();

    assert!(world.modules.routines.set_date("01/Feb/2024 - 00:00"));

    let zero_day = &world.modules.creation.zero_day;
    let police_network = greybel_test_support::future::block_on(
        world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                kind: Some(NetworkKind::Police),
                ..NetworkOptions::default()
            }),
    )
    .unwrap();
    let police_ip = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router(police_network),
    )
    .unwrap()
    .unwrap()
    .public_ip;

    assert!(
        !greybel_test_support::future::block_on(zero_day.is_hack_shop_rumor_available(&police_ip))
            .unwrap()
    );
    assert!(
        greybel_test_support::future::block_on(world.modules.libraries.debug.rumor_ip())
            .unwrap()
            .is_empty()
    );

    let shop_network = greybel_test_support::future::block_on(
        world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                kind: Some(NetworkKind::HackShop),
                ..NetworkOptions::default()
            }),
    )
    .unwrap();
    let shop_ip = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router(shop_network),
    )
    .unwrap()
    .unwrap()
    .public_ip;

    assert!(
        greybel_test_support::future::block_on(zero_day.is_hack_shop_rumor_available(&shop_ip))
            .unwrap()
    );
    assert!(
        !greybel_test_support::future::block_on(world.modules.libraries.debug.rumor_ip())
            .unwrap()
            .is_empty()
    );
}
