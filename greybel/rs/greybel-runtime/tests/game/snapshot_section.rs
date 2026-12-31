use super::key_capture::{close, connect, run, send_key, wait_for_title};
use crate::support::game::run_game_capture_test;

#[test]
fn should_leave_out_the_snapshot_sections_a_program_turns_off() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.init
greybel.disable_snapshot_sections(["input"])
wait(0.5)
state = term.state
term.title("off;" + state.hasIndex("width") + ";" + state.hasIndex("missed_press_count") + ";" + state.hasIndex("memory"))
wait(3)
greybel.enable_snapshot_sections(["input"])
keys = ""
start = time
while keys == "" and time - start < 10
	keys = greybel.active_keys.join("+")
	wait(0.05)
end while
term.title("on;" + keys)
greybel.disable_snapshot_sections(["terminal"])
wait(0.5)
size = term.size
state = term.state
term.title("terminal;" + state.hasIndex("width") + ";" + (size.width > 0) + ";" + state.hasIndex("missed_press_count"))
while true
	wait(1)
end while
"#,
        )
        .await;
        let off = wait_for_title(&client, pid, "off;").await;

        assert_eq!(off.title, "off;1;0;1");

        send_key(&client, pid, "focus:on").await;
        send_key(&client, pid, "keydown:W").await;

        let on = wait_for_title(&client, pid, "on;").await;

        assert_eq!(on.title, "on;w");

        send_key(&client, pid, "keyup:W").await;

        let terminal = wait_for_title(&client, pid, "terminal;").await;

        assert_eq!(terminal.title, "terminal;0;1;1");
        close(&client, pid).await;
        client.shutdown();
    });
}
