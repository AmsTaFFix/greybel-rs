use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, create_smtp_network, join_fixture, setup_player};
use crate::support::parity::{collect_snapshot_outcomes, compare_in_snapshot, compare_with_label};
use crate::support::remote::format_script_string;

#[tokio::test]
async fn should_match_intrinsics_for_ctf_events() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let event_name = format!("ParityMission{suffix}");
    let network = create_smtp_network(&client).await;

    join_fixture(&client, &network).await;
    client
        .setup_blockchain("Gb8134", &format!("ctfwallet{suffix}"))
        .await
        .unwrap();
    client.setup_mail("ctfplayer", "mailpass").await.unwrap();
    client.setup_ctf(&event_name).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let ctf = snapshot.ctf.as_ref().expect("the CTF fixture");
    let event = format_script_string(&ctf.name);
    let creator = format_script_string(&ctf.user);
    let script = format!(
        r#"print get_ctf({creator}, "badpass", {event})
print get_ctf({creator}, "oldpass", "MissingMission")
print get_ctf(null, "oldpass", {event})
print get_ctf({creator}, null, {event})
ctf = get_ctf({creator}, "oldpass", {event})
print typeof(ctf)
print ctf.get_description
print ctf.get_template
print ctf.get_creator_name
print ctf.get_mail_content
print ctf.player_success
print ctf.player_success
print reset_ctf_password(null)
print reset_ctf_password("123456789012345678901234567890123")
print reset_ctf_password("bad pass")
print reset_ctf_password("newpass2")
print get_ctf({creator}, "oldpass", {event})
print typeof(get_ctf({creator}, "newpass2", {event}))"#
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;

    // The game has no `rate_ctf_event` intrinsic, so use `CTF_Event.AddScore` through the bridge.
    let completed_snapshot = client.network_state().await.unwrap();
    let rating = format!(
        r#"admin = __get_internal_greybel()
print admin.rate_ctf_event({event}, 5, 4)
print admin.rate_ctf_event({event}, 5, 4)"#
    );
    let expected_outcome =
        collect_snapshot_outcomes(&[rating.as_str()], &user, &completed_snapshot).remove(0);

    assert!(!expected_outcome.is_failure, "{expected_outcome:?}");

    let mut actual_outputs = Vec::new();

    for _ in 0..2 {
        actual_outputs.push(client.rate_ctf(&ctf.name, 5, 4).await.unwrap().output);
    }

    assert_eq!(actual_outputs.join("\n"), expected_outcome.output.unwrap());
    client.shutdown();
}

#[tokio::test]
async fn should_treat_admin_so_as_an_unknown_library() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let script = "print include_lib(\"admin.so\"); print include_lib(\"/lib/admin.so\")";

    compare_with_label(
        &client,
        &user,
        &snapshot,
        "admin-so-is-unknown",
        &[script.to_owned()],
    )
    .await;
}

#[tokio::test]
async fn should_match_intrinsics_for_ctf_password_failures_without_an_account() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let scripts = [r#"print reset_ctf_password(null)
print reset_ctf_password("123456789012345678901234567890123")
print reset_ctf_password("bad pass")
print reset_ctf_password("newpass")
print reset_ctf_password("")"#
        .to_owned()];

    compare_in_snapshot(&client, &user, &snapshot, &scripts).await;
    client.shutdown();
}
