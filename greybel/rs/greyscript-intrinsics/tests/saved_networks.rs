use greybel_test_support::future::block_on;

use crate::support::saved_networks::{connect, create_world_with_networks, run};
use crate::support::{find_player_router, read_computer, read_router};

#[test]
fn should_save_the_networks_the_script_connects_to_most_recent_last() {
    let (world, alpha, bravo) = create_world_with_networks();
    let code = format!(
        "c = get_shell.host_computer\n{}\nwait(1.1)\n{}\nwait(1.1)\n{}\nwait(1.1)\n{}",
        connect(&world, alpha, "pw-a"),
        connect(&world, bravo, "wrong"),
        connect(&world, bravo, "pw-b"),
        connect(&world, alpha, "pw-a"),
    );

    let (output, error, world) = run(&code, world);

    assert_eq!(error, None);
    assert_eq!(output, "1\nCan't connect. Incorrect password.\n1\n1");

    let saved_networks: Vec<_> = block_on(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(world.handle.player()),
    )
    .unwrap()
    .into_iter()
    .map(|network| (network.essid, network.password, network.public_ip))
    .collect();

    assert_eq!(
        saved_networks,
        [
            ("bravo".to_owned(), "pw-b".to_owned(), "9.9.9.9".to_owned()),
            ("alpha".to_owned(), "pw-a".to_owned(), "8.8.8.8".to_owned()),
        ]
    );
}

#[test]
fn should_stay_on_the_most_recent_network_after_the_player_restarts() {
    let (world, alpha, bravo) = create_world_with_networks();
    let code = format!(
        "c = get_shell.host_computer\n{}\nwait(1.1)\n{}\nwait(1.1)\n{}\nprint c.reboot",
        connect(&world, alpha, "pw-a"),
        connect(&world, bravo, "pw-b"),
        connect(&world, alpha, "pw-a"),
    );

    let (output, error, world) = run(&code, world);

    assert_eq!(error, None);
    assert_eq!(output, "1\n1\n1\n1");
    assert_eq!(find_player_router(&world), alpha);
    assert_eq!(
        read_computer(&world, world.handle.player()).gateway,
        read_router(&world, alpha).local_ip
    );
}

#[test]
fn should_not_reconnect_the_player_in_safe_mode() {
    let (world, alpha, _) = create_world_with_networks();
    let code = format!(
        "c = get_shell.host_computer\n{}\nprint c.reboot(1)",
        connect(&world, alpha, "pw-a")
    );

    let (output, error, world) = run(&code, world);

    assert_eq!(error, None);
    assert_eq!(output, "1\n1");
    assert_eq!(find_player_router(&world), alpha);
    assert!(
        block_on(
            world
                .modules
                .core
                .computers
                .processes
                .is_in_safe_mode(world.handle.player())
        )
        .unwrap()
    );
}
