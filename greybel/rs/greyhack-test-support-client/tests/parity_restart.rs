use greybel_test_support::game::headless::Game;
use greyhack_behaviour::SAFE_MODE_TERMINAL;

use crate::support::game::{
    connect_test_client, create_router_ssh_network, join_fixture, setup_player,
};
use crate::support::parity_restart::{
    LAUNCH_PARENT_SCRIPT, LAUNCH_SCRIPT, SETUP, SETUP_PARENT, STATE, build_connect_script,
    find_router_pair,
};
use crate::support::restart::{Phase, compare_with_restarts};

#[tokio::test]
async fn should_match_intrinsics_for_the_saved_wifi_network_after_a_restart() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_router_ssh_network(&client, false).await;
    let snapshot = join_fixture(&client, &network).await;
    let (main_router, lan_router) = find_router_pair(&snapshot).expect("two routers with Wi-Fi");
    let (main_ip, lan_ip) = (main_router.local_ip.clone(), lan_router.local_ip.clone());
    let (connect_lan_script, connect_main_script) = (
        build_connect_script(&lan_router),
        build_connect_script(&main_router),
    );
    let phases = [
        Phase::Script(STATE),
        Phase::Script(&connect_lan_script),
        Phase::Script(&connect_main_script),
        Phase::Restart { safe_mode: false },
        Phase::Script(STATE),
        Phase::Script(&connect_lan_script),
        Phase::Restart { safe_mode: false },
        Phase::Script(STATE),
        Phase::Restart { safe_mode: true },
        Phase::Script(STATE),
        Phase::Restart { safe_mode: false },
        Phase::Script(STATE),
    ];

    let outcomes = compare_with_restarts(&client, &user, &snapshot, &phases).await;
    let read_output = |index: usize| outcomes[index].output.clone().unwrap_or_default();

    assert!(read_output(3).contains(&main_ip), "{}", read_output(3));
    assert!(!read_output(3).contains(&lan_ip), "{}", read_output(3));
    assert!(read_output(5).contains(&lan_ip), "{}", read_output(5));
    assert!(read_output(6).contains(&lan_ip), "{}", read_output(6));
    assert!(
        read_output(6).contains(SAFE_MODE_TERMINAL),
        "{}",
        read_output(6)
    );
    assert!(read_output(7).contains(&lan_ip), "{}", read_output(7));
    assert!(
        !read_output(7).contains(SAFE_MODE_TERMINAL),
        "{}",
        read_output(7)
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_launching_in_the_safe_mode_terminal() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let phases = [
        Phase::Script(SETUP),
        Phase::Script(LAUNCH_SCRIPT),
        Phase::Restart { safe_mode: true },
        Phase::Script(LAUNCH_SCRIPT),
        Phase::Restart { safe_mode: false },
        Phase::Script(LAUNCH_SCRIPT),
    ];

    let outcomes = compare_with_restarts(&client, &user, &snapshot, &phases).await;
    let read_output = |index: usize| outcomes[index].output.clone().unwrap_or_default();

    assert!(!read_output(1).contains("ran"), "{}", read_output(1));
    assert!(read_output(2).contains("ran"), "{}", read_output(2));
    assert!(!read_output(3).contains("ran"), "{}", read_output(3));
    client.shutdown();
}

#[tokio::test]
async fn should_refuse_gui_programs_in_the_safe_mode_terminal() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    client.configure_computer("", "gui_program").await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let phases = [
        Phase::Restart { safe_mode: true },
        Phase::TerminalScript("print get_shell.launch(\"/usr/bin/Notepad.exe\")", true),
    ];

    let outcomes = compare_with_restarts(&client, &user, &snapshot, &phases).await;

    assert_eq!(
        outcomes[0].output.as_deref(),
        Some("Error: Desktop GUI is not running.")
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_programs_typed_into_and_outside_the_safe_mode_terminal() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let phases = [
        Phase::Script(SETUP),
        Phase::Restart { safe_mode: true },
        Phase::TerminalScript(LAUNCH_SCRIPT, true),
        Phase::TerminalScript(LAUNCH_SCRIPT, false),
        Phase::TerminalScript(LAUNCH_SCRIPT, true),
    ];

    let outcomes = compare_with_restarts(&client, &user, &snapshot, &phases).await;
    let read_output = |index: usize| outcomes[index].output.clone().unwrap_or_default();

    assert!(read_output(1).contains("ran"), "{}", read_output(1));
    assert!(!read_output(2).contains("ran"), "{}", read_output(2));
    assert!(read_output(3).contains("ran"), "{}", read_output(3));
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_programs_launched_by_a_safe_mode_terminal_program() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let phases = [
        Phase::Script(SETUP),
        Phase::Script(SETUP_PARENT),
        Phase::Restart { safe_mode: true },
        Phase::TerminalScript(LAUNCH_PARENT_SCRIPT, true),
        Phase::TerminalScript(LAUNCH_PARENT_SCRIPT, false),
    ];

    let outcomes = compare_with_restarts(&client, &user, &snapshot, &phases).await;
    let read_output = |index: usize| outcomes[index].output.clone().unwrap_or_default();

    assert!(read_output(2).contains("ran"), "{}", read_output(2));
    assert!(!read_output(3).contains("ran"), "{}", read_output(3));
    client.shutdown();
}
