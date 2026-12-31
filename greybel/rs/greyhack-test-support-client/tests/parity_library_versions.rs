use greybel_test_support::future::block_on;
use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{LibraryKind, Reward, ServiceId};
use greyhack_test_support_client::protocol::test_support::LanNodeKind;
use greyhack_world::World;

use crate::support::game::{
    connect_test_client, create_hackshop_repository, find_fixture_target, join_fixture,
    setup_player,
};
use crate::support::mirror::parse_library;
use crate::support::parity::assert_success;
use crate::support::parity_library_updates::find_newest_library;
use crate::support::parity_library_versions::{
    AFTER_SCRIPT, BEFORE_SCRIPT, compare_after_release, compare_with_libraries, copy_with_libraries,
};

#[tokio::test]
async fn should_match_intrinsics_for_a_library_version_released_in_the_game() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    client
        .install_library(
            "",
            "aptclient.so",
            u8::try_from(Reward::Shell.code()).unwrap(),
        )
        .await
        .unwrap();

    let newest_content = find_newest_library(&client, "libssh.so").await;
    let snapshot = client.network_state().await.unwrap();
    let before_outcomes = compare_with_libraries(
        &client,
        &user,
        &snapshot,
        &[&newest_content],
        &[BEFORE_SCRIPT.to_owned()],
    )
    .await;

    let snapshot = client.network_state().await.unwrap();
    let (release_reply, after_outcomes) = compare_after_release(
        &client,
        &user,
        &snapshot,
        "libssh.so",
        &[AFTER_SCRIPT.to_owned()],
    )
    .await;
    let version = parse_library(&release_reply.after)
        .expect("the new library")
        .version;
    let output = after_outcomes[0].output.as_deref().expect("the script ran");

    assert_ne!(before_outcomes[0].output, after_outcomes[0].output);
    assert_ne!(
        parse_library(&release_reply.before)
            .expect("the library")
            .version,
        version
    );
    assert!(output.contains(&version), "{output}");
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_the_metaxploit_a_hack_shop_sells_after_a_release() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    client
        .install_library(
            "",
            "aptclient.so",
            u8::try_from(Reward::Shell.code()).unwrap(),
        )
        .await
        .unwrap();

    let shop = create_hackshop_repository(&client).await;
    let target = find_fixture_target(&shop, "repository");
    let address = target.local_ip.clone();
    let port = target.services[1].internal_port;
    let snapshot = join_fixture(&client, &shop).await;

    assert!(
        snapshot.nodes.iter().any(|node| matches!(
            &node.node,
            LanNodeKind::Computer(computer)
                if computer
                    .files
                    .iter()
                    .any(|file| file.path == ServiceId::Repository.config_path())
        )),
        "the shop has a repository"
    );

    let script = format!(
        "apt = include_lib(\"/lib/aptclient.so\"); mx = include_lib(\"/lib/metaxploit.so\"); pc = get_shell.host_computer; print apt.add_repo(\"{address}\", {port}); print apt.update; print pc.create_folder(home_dir, \"shop\"); print apt.install(\"metaxploit.so\", home_dir + \"/shop\"); print mx.load(home_dir + \"/shop/metaxploit.so\").version; print apt.check_upgrade(home_dir + \"/shop/metaxploit.so\")"
    );
    let (release_reply, outcomes) =
        compare_after_release(&client, &user, &snapshot, "libssh.so", &[script]).await;
    let version = parse_library(&release_reply.metaxploit_after)
        .expect("the new metaxploit")
        .version;

    assert_success(&outcomes);
    assert!(
        outcomes[0]
            .output
            .as_deref()
            .is_some_and(|output| output.contains(&version)),
        "{outcomes:?} {version}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_exploits_of_a_version_it_released() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let release_reply = client
        .release_library_version("libssh.so")
        .await
        .expect("the game releases a version");
    let before_library = parse_library(&release_reply.before).expect("the library");
    let after_library = parse_library(&release_reply.after).expect("the new library");
    let metaxploit = parse_library(&release_reply.metaxploit_before).expect("metaxploit");
    let metaxploit_after =
        parse_library(&release_reply.metaxploit_after).expect("the new metaxploit");

    let game_old = client
        .query_exploits("libssh.so", &before_library.version)
        .await
        .unwrap()
        .exploits;
    let game_new = client
        .query_exploits("libssh.so", &after_library.version)
        .await
        .unwrap()
        .exploits;

    let (copy_old, copy_new, copy_version, copy_metaxploit, copy_visible_new) =
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let world: World = copy_with_libraries(
                        &user,
                        &snapshot,
                        &[&release_reply.before, &release_reply.metaxploit_before],
                    );
                    let version = block_on(
                        world
                            .modules
                            .libraries
                            .versions
                            .release_library_version(LibraryKind::Ssh),
                    )
                    .expect("the version is released")
                    .expect("the library exists");
                    let old_offers = block_on(
                        world
                            .modules
                            .libraries
                            .shop
                            .exploit_offers(LibraryKind::Ssh, &before_library.version),
                    )
                    .expect("the offers are read")
                    .expect("the old version has offers");
                    let new_offers = block_on(
                        world
                            .modules
                            .libraries
                            .shop
                            .exploit_offers(LibraryKind::Ssh, &version),
                    )
                    .expect("the offers are read")
                    .expect("the new version has offers");
                    let metaxploit = block_on(
                        world
                            .modules
                            .libraries
                            .generator
                            .latest_full_library(LibraryKind::Metaxploit),
                    )
                    .expect("metaxploit is read")
                    .expect("metaxploit exists")
                    .version;

                    let visible_new = block_on(
                        world
                            .modules
                            .libraries
                            .generator
                            .latest_full_library(LibraryKind::Ssh),
                    )
                    .expect("the released library is read")
                    .expect("the released library exists")
                    .zones
                    .iter()
                    .filter(|zone| !zone.hide)
                    .map(|zone| zone.weaknesses.len())
                    .sum::<usize>();

                    (old_offers, new_offers, version, metaxploit, visible_new)
                })
                .join()
                .expect("the world runs")
        });

    assert_eq!(copy_version, after_library.version);
    assert_eq!(copy_metaxploit, metaxploit_after.version);
    assert_ne!(metaxploit.version, metaxploit_after.version);

    // Password exploits are not patched to the old version because their overflow call has a third password argument.
    let hidden_weaknesses = before_library
        .zones
        .iter()
        .filter(|zone| zone.hide)
        .map(|zone| zone.weaknesses.len())
        .sum::<usize>();
    let visible_weakness_iter = before_library
        .zones
        .iter()
        .filter(|zone| !zone.hide)
        .flat_map(|zone| &zone.weaknesses);
    let visible_weaknesses = visible_weakness_iter.clone().count();
    let patchable_count = visible_weakness_iter
        .filter(|weakness| weakness.reward != Reward::ChangePass)
        .count();
    let target = format!("libssh.so = v{}", before_library.version);
    let unpatched_prefix = format!("libssh.so >= v{}", before_library.version);
    let count_patched = |descriptions: Vec<&str>| {
        descriptions
            .iter()
            .filter(|description| description.contains(&target))
            .count()
    };
    let game_descriptions: Vec<&str> = game_old
        .iter()
        .map(|exploit| exploit.description.as_str())
        .collect();
    let copy_descriptions: Vec<&str> = copy_old
        .iter()
        .map(|offer| offer.description.as_str())
        .collect();

    assert_eq!(
        game_old.iter().filter(|exploit| exploit.is_patched).count(),
        patchable_count
    );
    assert_eq!(game_old.len(), visible_weaknesses + hidden_weaknesses);
    assert_eq!(copy_old.len(), game_old.len());
    assert_eq!(
        count_patched(game_descriptions.clone()),
        patchable_count + hidden_weaknesses
    );
    assert_eq!(
        count_patched(copy_descriptions.clone()),
        patchable_count + hidden_weaknesses
    );
    assert_eq!(
        game_descriptions
            .iter()
            .filter(|description| description.contains(&unpatched_prefix))
            .count(),
        visible_weaknesses - patchable_count
    );
    assert_eq!(
        copy_descriptions
            .iter()
            .filter(|description| description.contains(&unpatched_prefix))
            .count(),
        visible_weaknesses - patchable_count
    );

    // New visible zones are drawn independently, so compare offers with each world's own library.
    let later_prefix = format!("libssh.so >= v{}", after_library.version);
    let game_visible_new = after_library
        .zones
        .iter()
        .filter(|zone| !zone.hide)
        .map(|zone| zone.weaknesses.len())
        .sum::<usize>();

    assert_eq!(game_new.len(), game_visible_new, "{game_new:#?}");
    assert_eq!(copy_new.len(), copy_visible_new, "{copy_new:#?}");
    assert!(
        game_new
            .iter()
            .all(|exploit| exploit.description.contains(&later_prefix))
    );
    assert!(
        copy_new
            .iter()
            .all(|offer| offer.description.contains(&later_prefix))
    );
    client.shutdown();
}
