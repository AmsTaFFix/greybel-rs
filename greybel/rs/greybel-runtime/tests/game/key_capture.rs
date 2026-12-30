use std::cell::Cell;
use std::time::{Duration, Instant};

use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::provider::PollKey;
use greyhack_test_support_client::protocol::test_support::WindowImageReply;
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::player_window::WindowProgram;
use crate::support::game::{run_game_capture_test, run_game_image_test};
use crate::support::{Harness, MAIN};

pub(super) const PROGRAM_NAME: &str = "key_capture";
const REQUEST_TIME: Duration = Duration::from_secs(120);

#[test]
fn should_return_a_key_after_size_and_state_requests() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.init
term.resize(640, 360)
term.title("ready")
while poll_input != "w"
	wait(0.02)
end while
size = term.size
state = term.state
key = poll_input
term.title("done;" + key + ";" + size.width + "x" + size.height + ";" + state.width + "x" + state.height)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        send_key(&client, pid, "focus:on").await;
        send_key(&client, pid, "keydown:W").await;

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;w;640x360;640x360");
        assert_eq!((reply.content.width, reply.content.height), (640, 360));
        send_key(&client, pid, "keyup:W").await;
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_return_two_presses_from_one_poll_interval() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.init
term.title("ready")
first = ""
while first != "a"
	first = poll_input
	wait(0.02)
end while
second = ""
while second != "b"
	second = poll_input
	wait(0.02)
end while
term.title("done;" + first + "," + second)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "a")
            .await
            .expect("the first key is pressed");
        client
            .press_player_terminal_key(pid, "b")
            .await
            .expect("the second key is pressed");

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;a,b");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_read_a_typed_line_after_scene_drawing() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
view = scene.Scene.create(0, 0, 8, 8, 2, "ffffff")
view.show
term.title("ready")
line = user_input("Name? ")
term.title("done;" + line)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "neo")
            .await
            .expect("the line is typed");

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;neo");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_report_the_final_maximized_size() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.init
term.resize(640, 360)
term.maximize
size = term.size
start = time
state = term.state
while state.width != size.width and time - start < 3
	wait(0.05)
	state = term.state
end while
term.title("done;" + size.width + "x" + size.height + ";" + state.width + "x" + state.height)
while true
	wait(1)
end while
"#,
        )
        .await;

        let reply = wait_for_title(&client, pid, "done;").await;
        let sizes = reply.title.strip_prefix("done;").expect("the size title");
        let content = format!("{}x{}", reply.content.width, reply.content.height);

        // term.size waits for the animation; term.state reports the final size with the next snapshot after it.
        assert_eq!(sizes, format!("{content};{content}"));
        assert!(
            reply.content.width > 640 && reply.content.height > 360,
            "{sizes}"
        );
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_record_a_command_failure() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
view = scene.Scene.create(0, 0, 1, 1)
view.add_sprite(scene.ImagePack.create([], [[1, 1]]).images[0], 0, 0)
view.show
start = time
state = term.state
while (state == null or state.failure_count == 0) and time - start < 10
	wait(0.05)
	state = term.state
end while
kind = "none"
if state != null and state.failure_count > 0 then kind = state.failures[-1].kind
term.title("done;" + kind)
while true
	wait(1)
end while
"#,
        )
        .await;

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;sprite");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_capture_keys_sent_by_the_runtime() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
greybel.init
start = time
key = ""
while key != "w" and time - start < 10
	key = poll_input
	wait(0.02)
end while
print("key " + key)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let start = Instant::now();
        let is_sent = Cell::new(false);

        harness.page().handle(move |_: PollKey, response, _next| {
            let key = (!is_sent.get() && start.elapsed() >= Duration::from_secs(3)).then(|| {
                is_sent.set(true);

                Key::Char('w')
            });

            response.respond(KeyPollResult {
                key,
                presses: key.into_iter().collect::<Vec<_>>().into(),
                active_keys: Some(key.into_iter().collect()),
            });
        });

        let launch = harness.launch_in_game(port, false);
        let exit = harness
            .wait_on_io_with_advance(launch, super::RUN_TIME, Duration::from_millis(20))
            .await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(
            exit,
            Ok(crate::support::editor::Exit::Completion),
            "{output}"
        );
        assert!(output.contains("key w"), "{output}");
    });
}

#[test]
fn should_complete_the_handshake_and_return_keys_pressed_during_it() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
term.title("ready")
wait(1)
available = greybel.init
size = term.size
start = time
key = ""
while key == "" and time - start < 5
	key = greybel.poll_input
	wait(0.05)
end while
term.title("done;" + available + ";" + (size != null) + ";" + key)
while true
	wait(1)
end while
"#,
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        send_key(&client, pid, "focus:on").await;

        let start = Instant::now();

        while start.elapsed() < Duration::from_millis(2500) {
            send_key(&client, pid, "keydown:A").await;
            send_key(&client, pid, "keyup:A").await;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        let reply = wait_for_title(&client, pid, "done;").await;

        assert_eq!(reply.title, "done;1;1;a");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_report_every_key_down_until_its_key_up_or_deselection() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
greybel.init
last = ""
while true
	text = "keys;[" + greybel.active_keys.join("+") + "]"
	if text != last then
		term.title(text)
		last = text
	end if
	wait(0.02)
end while
"#,
        )
        .await;
        let steps = [
            ("focus:on", "keys;[]"),
            ("keydown:W", "keys;[w]"),
            ("keydown:LeftArrow", "keys;[w+LeftArrow]"),
            ("keyup:LeftArrow", "keys;[w]"),
            ("keyup:W", "keys;[]"),
            ("keydown:W", "keys;[w]"),
            ("focus:off", "keys;[]"),
        ];

        wait_for_title(&client, pid, "keys;[]").await;

        for (key, title) in steps {
            send_key(&client, pid, key).await;

            assert_eq!(wait_for_title(&client, pid, title).await.title, title);
        }

        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_report_only_the_latest_key_without_greybel_init() {
    // Grey Hack's poll_input returns "" within 250 ms of the previous call, so the program polls every 0.3 s.
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import term from "greybel:terminal"
term.title("poll;[]")
last = ""
while true
	key = poll_input
	if key != last then
		term.title("poll;[" + key + "]")
		last = key
	end if
	wait(0.3)
end while
"#,
        )
        .await;
        let steps = [
            ("keydown:W", "poll;[w]"),
            ("keydown:LeftArrow", "poll;[LeftArrow]"),
            ("keyup:LeftArrow", "poll;[]"),
        ];

        wait_for_title(&client, pid, "poll;[]").await;
        send_key(&client, pid, "focus:on").await;

        for (key, title) in steps {
            send_key(&client, pid, key).await;

            assert_eq!(wait_for_title(&client, pid, title).await.title, title);
        }

        send_key(&client, pid, "keyup:W").await;
        close(&client, pid).await;
        client.shutdown();
    });
}

pub(super) async fn connect(port: u16) -> TestClient {
    TestClient::connect(TestClientOptions {
        request_timeout: REQUEST_TIME,
        ..TestClientOptions::with_port(port)
    })
    .await
    .expect("the test-support client connects")
}

pub(super) async fn run(client: &TestClient, source: &str) -> i32 {
    client
        .run_in_player_terminal(&WindowProgram::build(source), PROGRAM_NAME)
        .await
        .expect("the program runs in a Terminal window")
        .pid
}

pub(super) async fn wait_for_title(
    client: &TestClient,
    pid: i32,
    prefix: &str,
) -> WindowImageReply {
    client
        .capture_player_terminal(pid, prefix)
        .await
        .unwrap_or_else(|error| panic!("the {prefix} window title: {error}"))
}

pub(super) async fn send_key(client: &TestClient, pid: i32, key: &str) {
    client
        .press_player_terminal_key(pid, key)
        .await
        .unwrap_or_else(|error| panic!("{key}: {error}"));
}

pub(super) async fn close(client: &TestClient, pid: i32) {
    client
        .close_player_terminal(pid)
        .await
        .expect("the window closes");
}
