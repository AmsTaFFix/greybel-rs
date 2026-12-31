use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, create_ssh_network, join_fixture, setup_player};
use crate::support::parity_logs::{build_connect_script, compare_typed_logs};
use crate::support::remote::build_fixture_account;

#[tokio::test]
async fn should_match_the_game_when_the_terminals_own_computer_reboots() {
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
    let rebooting_bash = format!(
        "{connect_script}\npc = shell.host_computer\npc.touch(\"/root\", \"bash.src\")\npc.File(\"/root/bash.src\").set_content(\"print get_shell.host_computer.reboot\")\nprint shell.build(\"/root/bash.src\", \"/bin\")\nprint shell.start_terminal\nprint \"back\""
    );

    compare_typed_logs(&client, &user, &rebooting_bash, &[]).await;
    client.shutdown();
}
