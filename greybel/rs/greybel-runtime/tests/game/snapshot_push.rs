use std::time::Duration;

use greyhack_test_support_client::TestClient;

use super::key_capture::{PROGRAM_NAME, close, connect, run, send_key, wait_for_title};
use super::player_window::WindowProgram;
use crate::support::game::{run_game_capture_test, run_game_feature_test};
use crate::support::window_image::WindowImage;

// Prompt, caret and scroll changes exceed this blinking-cursor tolerance.
const CURSOR_PIXELS: usize = 400;
const REQUEST_SECONDS: u32 = 5;
const CTRL_C_ROUNDS: usize = 10;
const MEDIAN_SOURCE: &str = r#"median = function(samples)
	values = samples[:]
	values.sort
	return round(values[floor(values.len / 2)], 2)
end function
"#;

#[test]
fn should_respond_to_requests_without_showing_their_prompt_and_return_keys_typed_meanwhile() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            &format!(
                r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
available = greybel.init
scene.palette(["ff0000"])
transaction = greybel.Transaction.create
term.title("ready;" + available)
wait(1)
term.title("requests;")
count = 0
successes = 0
start = time
while time - start < {REQUEST_SECONDS}
	transaction.begin
	scene.palette(["ff0000"])
	if transaction.commit.is_applied then successes += 1
	count += 1
end while
term.maximize
size = term.size
term.title("measured;" + (successes == count) + ";" + size.width + "x" + size.height + ";" + count)
wait(1)
term.title("keys;")
keys = []
start = time
while keys.len < 3 and time - start < 30
	transaction.begin
	transaction.commit
	for press in greybel.key_history
		keys.push(press.key)
	end for
end while
term.title("typed;" + keys.join(","))
while true
	wait(1)
end while
"#
            ),
        )
        .await;
        let ready = wait_for_title(&client, pid, "ready;").await;

        WindowImage::save("request-ready", &ready);
        assert_eq!(ready.title, "ready;1");

        let mut differences = Vec::new();

        for index in 0..3 {
            let during = wait_for_title(&client, pid, "requests;").await;

            WindowImage::save(&format!("request-during-{index}"), &during);
            differences.push(WindowImage::count_differences(&during, &ready));
        }

        let after_measure = wait_for_title(&client, pid, "measured;").await;

        WindowImage::save("request-maximized", &after_measure);
        assert!(
            after_measure.title.starts_with(&format!(
                "measured;1;{}x{};",
                after_measure.content.width, after_measure.content.height
            )),
            "{}",
            after_measure.title
        );
        println!("REQUEST_TITLE {}", after_measure.title);

        let before_input = wait_for_title(&client, pid, "keys;").await;

        send_key(&client, pid, "focus:on").await;
        for key in [
            "keydown:A",
            "keyup:A",
            "keydown:B",
            "keyup:B",
            "keydown:Return",
            "keyup:Return",
        ] {
            send_key(&client, pid, key).await;
            tokio::time::sleep(Duration::from_millis(30)).await;
        }

        let after_input = wait_for_title(&client, pid, "typed;").await;

        WindowImage::save("request-typed", &after_input);
        differences.push(WindowImage::count_differences(&after_input, &before_input));
        assert_eq!(after_input.title, "typed;a,b,Enter");
        assert!(
            differences.iter().all(|count| *count <= CURSOR_PIXELS),
            "{differences:?}"
        );
        println!("REQUEST_CONTENT_DIFFERENCES {differences:?}");
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_show_only_the_prompt_text_without_the_extension() {
    run_game_feature_test(env!("CARGO_TARGET_TMPDIR"), &[], |port| async move {
        let client = connect(port).await;
        let sources = [
            (
                "vanilla-init",
                r#"#import greybel from "greybel:util"
print("before")
available = greybel.init
print("available " + available)
while true
	wait(1)
end while
"#,
            ),
            (
                "vanilla-plain",
                r#"print("before")
user_input("Press any key to continue", false, true)
print("available 0")
while true
	wait(1)
end while
"#,
            ),
        ];
        let mut prompts = Vec::new();
        let mut results = Vec::new();

        for (name, source) in sources {
            let pid = run(&client, source).await;

            tokio::time::sleep(Duration::from_secs(3)).await;

            let prompt = wait_for_title(&client, pid, "").await;

            WindowImage::save(&format!("{name}-prompt"), &prompt);
            send_key(&client, pid, "focus:on").await;
            send_key(&client, pid, "keydown:Tab").await;
            send_key(&client, pid, "keyup:Tab").await;
            tokio::time::sleep(Duration::from_secs(2)).await;

            let result = wait_for_title(&client, pid, "").await;

            WindowImage::save(&format!("{name}-after"), &result);
            prompts.push(prompt);
            results.push(result);
            close(&client, pid).await;
        }

        assert_eq!(
            WindowImage::count_differences(&prompts[0], &prompts[1]),
            0,
            "the prompts differ"
        );
        assert!(
            WindowImage::count_differences(&results[0], &results[1]) <= CURSOR_PIXELS,
            "init didn't print available 0"
        );
        client.shutdown();
    });
}

#[test]
fn should_give_a_plain_program_plain_keys_after_an_init_program_ended() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            &format!(
                r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
{}
greybel.init
term.title("init;" + home_dir + ";" + build)
start = time
while time - start < 2
	poll_input
	wait(0.02)
end while
"#,
                create_plain_program_setup()
            ),
        )
        .await;
        let home = read_home(&wait_for_title(&client, pid, "init;").await.title);

        send_key(&client, pid, "focus:on").await;
        for _ in 0..20 {
            send_key(&client, pid, "keydown:W").await;
            send_key(&client, pid, "keyup:W").await;
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        tokio::time::sleep(Duration::from_secs(2)).await;
        WindowImage::save(
            "shell-after-init-program",
            &wait_for_title(&client, pid, "").await,
        );

        assert_eq!(
            run_plain_program(&client, pid, &home).await,
            "plain;1:97,1:97,1:97"
        );
        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
fn should_end_the_program_at_ctrl_c_during_requests() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            &format!(
                r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
{}
greybel.init
transaction = greybel.Transaction.create
term.title("requests;" + home_dir + ";" + build)
while true
	transaction.begin
	scene.palette(["ff0000"])
	transaction.commit
	term.resize(640, 360)
	term.size
end while
"#,
                create_plain_program_setup()
            ),
        )
        .await;
        let home = read_home(&wait_for_title(&client, pid, "requests;").await.title);

        send_key(&client, pid, "focus:on").await;
        send_key(&client, pid, "keydown:ctrl+C").await;
        send_key(&client, pid, "keyup:C").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        WindowImage::save(
            "ctrl-c-during-requests",
            &wait_for_title(&client, pid, "").await,
        );

        assert_eq!(
            run_plain_program(&client, pid, &home).await,
            "plain;1:97,1:97,1:97"
        );
        close(&client, pid).await;
        client.shutdown();
    });
}

/// Grey Hack clears a Ctrl+C that reaches the server while the program runs between requests at the program's next
/// `user_input`, so the program ends only if that request gets no response.
#[test]
fn should_end_the_program_at_every_ctrl_c_during_requests() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
transaction = greybel.Transaction.create
term.title("requests;" + home_dir + ";" + params.join(" "))
while true
	transaction.begin
	scene.palette(["ff0000"])
	transaction.commit
	term.resize(640, 360)
	term.size
end while
"#,
        )
        .await;
        let home = read_home(&wait_for_title(&client, pid, "requests;").await.title);

        send_key(&client, pid, "focus:on").await;
        for round in 1..=CTRL_C_ROUNDS {
            send_key(&client, pid, "keydown:ctrl+C").await;
            send_key(&client, pid, "keyup:C").await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            client
                .press_player_terminal_key(pid, &format!("{home}/{PROGRAM_NAME} {round}"))
                .await
                .expect("the program's command is typed");

            let title = format!("requests;{home};{round}");

            assert_eq!(wait_for_title(&client, pid, &title).await.title, title);
        }

        close(&client, pid).await;
        client.shutdown();
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_snapshot_push_costs() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = connect(port).await;
        let pid = run(
            &client,
            &format!(
                r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
{MEDIAN_SOURCE}
start = time
available = greybel.init
detect = (time - start) * 1000
term.title("ready")
keys = []
previous = ""
while keys.len < 8
	key = poll_input
	if key.len == 1 and code(key) >= 19968 and key != previous then
		previous = key
		press = code(key) - 19968
		now = floor(time * 1000) % 20000
		keys.push((now - press + 20000) % 20000)
		term.title("sample;" + keys.len)
	end if
	wait(0.02)
end while
transaction = greybel.Transaction.create
commits = []
for i in range(1, 8)
	wait(0.3)
	transaction.begin
	scene.palette(["ff0000"])
	start = time
	transaction.commit
	commits.push((time - start) * 1000)
end for
term.resize(640, 360)
wait(1)
start = time
term.maximize
size = term.size
maximize = (time - start) * 1000
view = scene.Scene.create(0, 0, 8, 8)
box = view.add_rectangle(0, 0, 4, 4, "ff0000")
updates = []
for i in range(1, 60)
	box.move(i % 4, 0)
	view.show
	before = time
	greybel.update
	updates.push((time - before) * 1000)
	wait(0.02)
end for
term.title("done;" + available + ";" + round(detect, 2) + ";" + median(keys) + ";" + median(commits) + ";" + round(maximize, 2) + ";" + size.width + "x" + size.height + ";" + median(updates) + "|" + keys.join(",") + "|" + commits.join(",") + "|" + updates.join(","))
while true
	wait(1)
end while
"#
            ),
        )
        .await;

        wait_for_title(&client, pid, "ready").await;
        client
            .press_player_terminal_key(pid, "focus:on")
            .await
            .expect("focused");
        for index in 1..=8 {
            client
                .press_player_terminal_key(pid, "timed")
                .await
                .expect("the timed key is pressed");
            wait_for_title(&client, pid, &format!("sample;{index}")).await;
        }

        let reply = wait_for_title(&client, pid, "done;").await;

        println!("SNAPSHOT_PUSH_COSTS {}", reply.title);
        println!(
            "SNAPSHOT_PUSH_CONTENT_SIZE {}x{}",
            reply.content.width, reply.content.height
        );
        close(&client, pid).await;
        client.shutdown();
    });
}

fn create_plain_program_setup() -> String {
    let source = WindowProgram::build(
        r#"#import term from "greybel:terminal"
keys = []
while keys.len < 3
	key = poll_input
	if key != "" then keys.push(key.len + ":" + key.code)
	wait(0.3)
end while
term.title("plain;" + keys.join(","))
while true
	wait(1)
end while
"#,
    );
    let literal = source
        .replace('"', "\"\"")
        .replace('\n', "\" + char(10) + \"");

    format!(
        r#"computer = get_shell.host_computer
computer.touch(home_dir, "plain.src")
computer.File(home_dir + "/plain.src").set_content("{literal}")
build = get_shell.build(home_dir + "/plain.src", home_dir)"#
    )
}

fn read_home(title: &str) -> String {
    let parts: Vec<&str> = title.split(';').collect();

    assert_eq!(parts.get(2), Some(&""), "{title}");

    parts[1].to_owned()
}

async fn run_plain_program(client: &TestClient, pid: i32, home: &str) -> String {
    client
        .press_player_terminal_key(pid, &format!("{home}/plain"))
        .await
        .expect("the program's path is typed");
    tokio::time::sleep(Duration::from_secs(1)).await;
    for _ in 0..3 {
        client
            .press_player_terminal_key(pid, "a")
            .await
            .expect("the key is pressed");
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    let reply = wait_for_title(client, pid, "plain;").await;

    WindowImage::save("shell-plain-program", &reply);

    reply.title
}
