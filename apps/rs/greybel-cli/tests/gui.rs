use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::process::{Child, ChildStderr};

use crate::support::Project;

const LOGIN: &str = "w = create_window(\"Login\", 300, 200)
w.add_label(\"hello\", \"Welcome\")
w.add_input(\"user\", \"\")
w.add_input(\"pass\", \"\", 1)
w.add_button(\"ok\", \"OK\")
w.show
e = w.wait_event
print(\"event \" + e.type + \" \" + e.id)
print(\"user \" + e.values.user + \" pass \" + e.values.pass)
w.close";

const LOGIN_EVENTS: &str = r#"[
    { "set": { "user": "bob", "pass": "secret" }, "at_seconds": 0.2 },
    { "click": "ok", "at_seconds": 0.4 }
]"#;

#[test]
fn should_print_the_window_state_at_its_show_and_close_with_gui_off() {
    let project = Project::new(&[(
        "main.src",
        // Grey Hack makes a window at least 120 high.
        "w = create_window(\"Notes\", 200, 100)\nw.add_label(\"l\", \"Hi\")\nw.show\nwait(0.3)\nw.close",
    )]);

    let run = project.run(&["execute", "main.src", "--gui", "off"], "");
    let stderr = run.stderr();

    assert!(run.success(), "{run:?}");
    assert!(
        stderr.contains("window 1 \"Notes\" 200×120 shown at")
            && stderr.contains("closed at")
            && stderr.matches("  label     l          \"Hi\"").count() == 2,
        "{stderr}"
    );
    assert!(
        stderr.contains("With --gui off the window takes no events"),
        "{stderr}"
    );
}

#[test]
fn should_play_the_gui_events_of_a_file_into_a_login_form() {
    let project = Project::new(&[("main.src", LOGIN), ("events.json", LOGIN_EVENTS)]);

    let run = project.run(&["execute", "main.src", "--gui-events", "events.json"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "event click ok\nuser bob pass secret\n");
    assert!(
        run.stderr().contains(" click ok → sent")
            && run.stderr().contains("program events: ")
            && run.stderr().contains(" click ok values {"),
        "{run:?}"
    );
}

#[test]
fn should_send_an_at_wait_event_before_the_programs_counted_read() {
    let project = Project::new(&[
        (
            "main.src",
            "w = create_window(\"Poll\")\nw.add_button(\"ok\", \"OK\")\nw.show\nn = 0\nwhile true\n  n = n + 1\n  \
             e = w.poll_event\n  if e then break\n  wait(0.15)\nend while\nprint([n, e.type, e.id])",
        ),
        ("events.json", r#"[{ "click": "ok", "at_wait": 3 }]"#),
    ]);

    let run = project.run(&["execute", "main.src", "--gui-events", "events.json"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "[3, \"click\", \"ok\"]\n");
}

#[test]
fn should_report_refused_and_unsent_gui_events() {
    let project = Project::new(&[
        (
            "main.src",
            "w = create_window(\"T\")\nw.add_button(\"ok\", \"OK\")\nw.add_button(\"off\", \"Off\").set_enabled(0)\n\
             w.show\nwait(0.6)",
        ),
        (
            "events.json",
            r#"[{ "click": "off", "at_seconds": 0.1 }, { "click": "ok", "window": 2 }]"#,
        ),
    ]);

    let run = project.run(&["execute", "main.src", "--gui-events", "events.json"], "");
    let stderr = run.stderr();

    assert!(run.success(), "{run:?}");
    assert!(
        stderr.contains("click off → refused: widget off is disabled")
            && stderr.contains("click ok → not performed: window 2 was never shown"),
        "{stderr}"
    );
}

#[test]
fn should_refuse_gui_events_that_cant_play() {
    let project = Project::new(&[
        ("main.src", "print(1)"),
        ("reads.json", r#"[{ "click": "ok", "at_wait": 1 }]"#),
        (
            "bad.json",
            r#"[{ "click": "ok", "at_wait": 1, "at_seconds": 1 }]"#,
        ),
    ]);
    let cases = [
        (
            vec!["--gui-events", "reads.json", "--env-type", "in-game"],
            "`at_wait` counts the simulator's reads",
        ),
        (
            vec!["--gui-events", "reads.json", "--gui", "browser"],
            "use it with --gui off",
        ),
        (
            vec!["--gui-events", "bad.json"],
            "bad.json: window event 1 has both `at_seconds` and `at_wait`.",
        ),
    ];

    for (options, message) in cases {
        let mut arguments = vec!["execute", "main.src"];

        arguments.extend(options);

        let run = project.run(&arguments, "");

        assert!(!run.success() && run.stderr().contains(message), "{run:?}");
    }
}

#[test]
fn should_write_the_window_screenshot_at_the_end_of_the_run() {
    let project = Project::new(&[("main.src", LOGIN), ("events.json", LOGIN_EVENTS)]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--gui-events",
            "events.json",
            "--window-screenshot",
            "window.png",
        ],
        "",
    );
    let png = std::fs::read(project.path("window.png")).expect("the window screenshot");

    assert!(run.success(), "{run:?}");
    assert!(
        run.stderr()
            .contains("Saved the script window to window.png.")
    );
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(
        u32::from_be_bytes(png[16..20].try_into().expect("width")) > 300,
        "{run:?}"
    );
}

#[test]
fn should_serve_the_window_to_a_page_that_has_the_token() {
    let project = Project::new(&[("main.src", LOGIN)]);
    let mut child = project.spawn(&["execute", "main.src", "--gui", "browser"]);
    let mut stderr = BufReader::new(child.stderr.take().expect("the error output"));
    let url = PageClient::read_url(&mut stderr, &mut child);
    let (address, token) = PageClient::split(&url);
    let invalid_token_response =
        PageClient::request(address, "GET", &format!("/{}/", "0".repeat(32)), "");
    let foreign_origin_response =
        PageClient::request_from(address, &format!("/{token}/ops"), "http://example.com");
    let ops = PageClient::read_first_event(address, &format!("/{token}/ops"));
    let event_response = PageClient::request(
        address,
        "POST",
        &format!("/{token}/event"),
        r#"{"window": 1, "id": "ok", "kind": 0, "values": {"user": "web", "pass": "pw"}}"#,
    );
    let output = child.wait_with_output().expect("greybel ends");

    assert!(
        invalid_token_response.starts_with("HTTP/1.1 404"),
        "{invalid_token_response}"
    );
    assert!(
        foreign_origin_response.starts_with("HTTP/1.1 403"),
        "{foreign_origin_response}"
    );
    assert!(ops.starts_with("event: ops\ndata: "), "{ops}");
    assert!(
        event_response.starts_with("HTTP/1.1 204"),
        "{event_response}"
    );
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "event click ok\nuser web pass pw\n"
    );
}

struct PageClient;

impl PageClient {
    fn read_url(stderr: &mut BufReader<ChildStderr>, child: &mut Child) -> String {
        let mut line = String::new();

        loop {
            line.clear();

            let size = stderr.read_line(&mut line).expect("the error output");

            if let Some((_, url)) = line.trim_end().split_once("\"Login\": ") {
                return url.to_owned();
            }

            if size == 0 || line.contains("as with --gui off") {
                let _ = child.kill();

                panic!(
                    "greybel printed no window address: {}\nBuild greybel/ts/greyhack-script-window-page before the \
                     CLI so its page is embedded.",
                    line.trim_end()
                );
            }
        }
    }

    fn split(url: &str) -> (&str, &str) {
        let tail = url.strip_prefix("http://").expect("an http address");
        let (address, path) = tail.split_once('/').expect("a path");

        (address, path.trim_end_matches('/'))
    }

    fn request(address: &str, method: &str, path: &str, body: &str) -> String {
        Self::send(
            address,
            &format!(
                "{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    }

    fn request_from(address: &str, path: &str, origin: &str) -> String {
        Self::send(
            address,
            &format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nOrigin: {origin}\r\n\r\n"),
        )
    }

    fn send(address: &str, request: &str) -> String {
        let mut stream = TcpStream::connect(address).expect("the page server");
        let mut response = String::new();

        stream
            .write_all(request.as_bytes())
            .expect("sends the request");
        stream
            .read_to_string(&mut response)
            .expect("reads the response");

        response
    }

    fn read_first_event(address: &str, path: &str) -> String {
        let stream = TcpStream::connect(address).expect("the page server");
        let mut reader = BufReader::new(stream.try_clone().expect("a stream"));

        (&stream)
            .write_all(format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes())
            .expect("sends the request");

        let mut line = String::new();

        while line != "\r\n" {
            line.clear();
            reader.read_line(&mut line).expect("a header");
        }

        let mut event = String::new();

        while !event.ends_with("\n\n") {
            reader.read_line(&mut event).expect("an event line");
        }

        event
    }
}
