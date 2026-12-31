use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{LogAction, Reward};

use crate::support::game::{
    connect_test_client, create_ssh_network, create_two_computer_network, join_fixture,
    setup_player,
};
use crate::support::metaxploit::{
    build_fixture_weakness, build_overflow_script, find_computer_library,
    resolve_fixture_reply_weakness,
};
use crate::support::parity::collect_game_outcomes;
use crate::support::parity_logs::{
    LOG_DATE, build_connect_script, collect_game_interactive_outcomes, collect_log_entries,
    compare_logs, compare_typed_logs,
};
use crate::support::remote::{ServiceAccount, build_fixture_account};

#[tokio::test]
async fn should_match_intrinsics_for_connection_logs() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let public_account = build_fixture_account(&network, "ssh", "ssh", true);
    let port = public_account.port;
    let forwarded_password = public_account.root_password;
    let snapshot = join_fixture(&client, &network).await;
    let public_ip = snapshot.public_ip.clone();
    let scripts = [
        format!(
            "{}\nprint typeof(shell)\n{LOG_DATE}",
            build_connect_script(
                &account.address,
                account.port,
                "root",
                &account.root_password
            )
        ),
        format!(
            "print typeof(get_shell.connect_service(\"{}\", {}, \"root\", \"wrong\", \"ssh\"))",
            account.address, account.port
        ),
        format!(
            "{}\nprint typeof(shell)\n{LOG_DATE}",
            build_connect_script(
                &account.address,
                account.port,
                &account.user,
                &account.password
            )
        ),
        format!(
            "{}\nprint typeof(shell)\n{LOG_DATE}",
            build_connect_script(&public_ip, port, "root", &forwarded_password)
        ),
    ];

    for script in &scripts {
        compare_logs(&client, &user, script).await;
    }

    client.advance_clock(86_400).await.unwrap();
    compare_logs(&client, &user, &scripts[0]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_delete_logs() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let _snapshot = join_fixture(&client, &network).await;
    let connect_script = build_connect_script(
        &account.address,
        account.port,
        "root",
        &account.root_password,
    );
    let scripts = [
        "pc = get_shell.host_computer\npc.touch(home_dir, \"missing.txt\")\nprint pc.File(home_dir + \"/missing.txt\").delete\nprint pc.File(\"/var/system.log\").date".to_owned(),
        "pc = get_shell.host_computer\npc.create_folder(home_dir, \"dir\")\npc.touch(home_dir + \"/dir\", \"inner.txt\")\nprint pc.File(home_dir + \"/dir\").delete".to_owned(),
        "pc = get_shell.host_computer\nprint pc.File(\"/etc/passwd\").delete".to_owned(),
        format!(
            "{connect_script}\npc = shell.host_computer\npc.touch(\"/home/guest\", \"missing.txt\")\nprint pc.File(\"/home/guest/missing.txt\").delete\n{LOG_DATE}"
        ),
        format!(
            "{connect_script}\npc = shell.host_computer\nprint pc.File(\"/var/system.log\").delete\nprint pc.File(\"/var/system.log\") == null\n{LOG_DATE}"
        ),
    ];

    for script in &scripts {
        compare_logs(&client, &user, script).await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_net_use_logs() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let local_account = build_fixture_account(&network, "ssh", "ssh", false);
    let public_account = build_fixture_account(&network, "ssh", "ssh", true);
    let ssh_ip = local_account.address;
    let ssh_port = local_account.port;
    let public_port = public_account.port;
    let snapshot = join_fixture(&client, &network).await;
    let public_ip = snapshot.public_ip.clone();
    let scripts = [
        format!(
            "mx = include_lib(\"/lib/metaxploit.so\")\nprint typeof(mx.net_use(\"{ssh_ip}\", {ssh_port}))"
        ),
        format!(
            "mx = include_lib(\"/lib/metaxploit.so\")\nprint typeof(mx.net_use(\"{public_ip}\", {public_port}))"
        ),
        format!(
            "mx = include_lib(\"/lib/metaxploit.so\")\nprint typeof(mx.net_use(\"{public_ip}\", 0))"
        ),
        format!(
            "mx = include_lib(\"/lib/metaxploit.so\")\nprint typeof(mx.net_use(\"{ssh_ip}\", 9999))"
        ),
    ];

    for script in &scripts {
        compare_logs(&client, &user, script).await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_exploit_logs() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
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
    let (address, shell_weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let shell = build_overflow_script("", Some((&ssh_ip, ssh_port)), address, shell_weakness, "");
    let bad_address_script =
        build_overflow_script("", Some((&ssh_ip, ssh_port)), "0xBAD", shell_weakness, "");

    compare_logs(&client, &user, &bad_address_script).await;
    compare_logs(&client, &user, &shell).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_terminal_close_logs() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let _snapshot = join_fixture(&client, &network).await;
    let connect_script = build_connect_script(
        &account.address,
        account.port,
        "root",
        &account.root_password,
    );
    let exit_commands = ["exit".to_owned()];
    let custom_bash = format!(
        "{connect_script}\npc = shell.host_computer\npc.touch(\"/root\", \"bash.src\")\npc.File(\"/root/bash.src\").set_content(\"print 1\")\nprint shell.build(\"/root/bash.src\", \"/bin\")\nprint shell.start_terminal\n{LOG_DATE}"
    );
    let cases = [
        (
            format!("{connect_script}\nprint shell.start_terminal\nprint \"back\"\n{LOG_DATE}"),
            vec!["whoami".to_owned(), "exit".to_owned()],
        ),
        (
            format!(
                "{connect_script}\nprint shell.start_terminal\nprint shell.start_terminal\nprint \"back\""
            ),
            vec!["exit".to_owned(), "exit".to_owned()],
        ),
        (
            "print get_shell.start_terminal".to_owned(),
            exit_commands.to_vec(),
        ),
        (custom_bash, Vec::new()),
    ];

    for (script, inputs) in &cases {
        compare_typed_logs(&client, &user, script, inputs).await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_log_the_address_before_the_last_hop() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    setup_player(&client).await;

    let player_ip = client
        .network_state()
        .await
        .expect("the network is read")
        .public_ip;
    let network = create_two_computer_network(&client).await;
    let entry = build_fixture_account(&network, "first", "ssh", true);
    let first = build_fixture_account(&network, "first", "ssh", false);
    let second = build_fixture_account(&network, "second", "ssh", false);
    let public_second = build_fixture_account(&network, "second", "ssh", true);
    let connect_script =
        build_connect_script(&entry.address, entry.port, "root", &entry.root_password);
    let format_login = |target: &ServiceAccount| {
        format!(
            "connect_service(\"{}\", {}, \"root\", \"{}\", \"ssh\")",
            target.address, target.port, target.root_password
        )
    };

    for (name, target) in [
        ("same", &first),
        ("local", &second),
        ("public", &public_second),
    ] {
        let login = format_login(target);
        let script = format!(
            "{connect_script}\npc = shell.{login}.host_computer\npc.touch(\"/root\", \"{name}.txt\")\nprint pc.File(\"/root/{name}.txt\").delete"
        );
        let outcomes = collect_game_outcomes(&client, &[&script]).await;

        assert!(!outcomes[0].is_failure, "{outcomes:?}");
    }

    let login = format_login(&first).replace('"', "\"\"");
    let script = format!(
        "{connect_script}\npc = shell.host_computer\npc.touch(\"/root\", \"connect.src\")\npc.File(\"/root/connect.src\").set_content(\"get_shell.{login}.start_terminal\")\nshell.build(\"/root/connect.src\", \"/root\")\nshell.start_terminal\nprint \"back\""
    );
    let inputs = ["/root/connect", "exit", "exit"].map(str::to_owned);
    let outcomes = collect_game_interactive_outcomes(&client, &script, &inputs).await;

    assert!(!outcomes[0].is_failure, "{outcomes:?}");

    let public_ip = &network.public_ip;
    let entries = collect_log_entries(&join_fixture(&client, &network).await);
    let find_addresses = |target: &ServiceAccount, action: LogAction| -> Vec<(&str, &str)> {
        entries[&target.address]
            .iter()
            .filter(|entry| entry.action == action)
            .map(|entry| (&*entry.file, &*entry.ip))
            .collect()
    };

    assert_ne!(&*player_ip, &**public_ip);
    assert_eq!(
        find_addresses(&first, LogAction::Remove),
        [("/root/same.txt", &*player_ip)]
    );
    assert_eq!(
        find_addresses(&second, LogAction::Remove),
        [
            ("/root/local.txt", &**public_ip),
            ("/root/public.txt", &**public_ip)
        ]
    );
    assert_eq!(
        find_addresses(&first, LogAction::Close),
        [("", &*player_ip), ("", &*player_ip)]
    );
    client.shutdown();
}
