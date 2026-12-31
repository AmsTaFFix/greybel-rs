use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use greybel_io::{GuiEventKind, GuiHost, GuiOp};
use greybel_io_web::PageGuiServer;
use greybel_test_support::game::headless::RUN_TIME;
use greyhack_message_hook_client::ContextOptions;

use crate::support::editor::{Exit, Terminate};
use crate::support::game::{run_game_test, set_breakpoints_on_io};
use crate::support::hook_desktop::{
    PROGRAM_NAME, connect_test_client, run_game_desktop_test, wait_for_disposal,
};
use crate::support::runtime::create_breakpoint;
use crate::support::script_gui::{GuiParity, GuiRun};
use crate::support::script_page::{PageTrigger, ScriptPage};
use crate::support::{Harness, MAIN};

/// `wait(0.01)` advances one step; coarser steps skip flush spacing.
const STEP: Duration = Duration::from_millis(10);

const RETURNS: &str = r#"w = create_window("T")
print([typeof(w), create_window(1), create_window("T", "x")])
print([w.add_label(""), w.add_label(1), w.add_label("a", 1), w.add_input("i", "", "x")])
print([add_input({}, "i", "", "x"), add_input({}, "i"), add_label(new w, "i")])
print([w.add_dropdown("d", "x"), w.add_list("li", [1, "x" * 65]), w.add_textarea("t", "", "x")])
print([w.add_dropdown("dn", null), w.add_list("ln", null)])
print([w.add_checkbox("c", "", "x"), w.add_progress("p", "x"), w.add_input("i", 1)])
l = w.add_label("l", "hi")
r = w.add_row("r")
print([typeof(l), typeof(r), r.add_button("b").classID])
print([l.set_text(1), l.set_text("x"), set_text(r, "x"), l.set_enabled("x"), l.set_visible("x")])
print([l.set_color(1), set_items(l, 1), l.get_value, get_value(r), set_value(r, 1)])
i = w.add_input("in", "abc", 1)
c = w.add_checkbox("cb", "x", 5)
p = w.add_progress("p", 0.1 + 0.2)
d = w.add_dropdown("d", ["a", "b"], 1)
print([i.get_value, c.get_value, p.get_value == 0.1 + 0.2, d.get_value, w.add_list("ls").get_value])
print([p.set_value(1e-5), p.get_value, d.set_items(["x"]), d.get_value])
print([w.show, w.show, remove_widget(w), close_window(l), l.remove, l.set_text("y"), l.remove])
print([w.close, w.close, w.add_label("z"), w.poll_event, w.wait_event, i.get_value])"#;

const RESULT_LINES: [&str; 13] = [
    "[\"window\", \"create_window: Invalid arguments\", \"create_window: Invalid arguments\"]",
    "[\"add_label: Invalid arguments\", \"add_label: Invalid arguments\", \"add_label: Invalid arguments\", \"add_input: Invalid arguments\"]",
    "[\"add_input: Invalid arguments\", null, null]",
    "[\"add_dropdown: Invalid arguments\", \"add_list: Invalid arguments\", \"add_textarea: Invalid arguments\"]",
    "[\"add_dropdown: Invalid arguments\", \"add_list: Invalid arguments\"]",
    "[\"add_checkbox: Invalid arguments\", \"add_progress: Invalid arguments\", \"add_input: Invalid arguments\"]",
    "[\"widget\", \"container\", \"widget\"]",
    "[\"set_text: Invalid arguments\", 1, null, \"set_enabled: Invalid arguments\", \"set_visible: Invalid arguments\"]",
    "[\"set_color: Invalid arguments\", \"set_items: Invalid arguments\", null, null, null]",
    "[\"abc\", 1, 1, 1, -1]",
    "[1, 0.00001, 1, 0]",
    "[1, 1, null, null, 1, null, null]",
    "[1, null, null, null, null, null]",
];

const CRASHES: [(&str, &str); 25] = [
    (
        "create_window(\"x\" * 65)",
        "create_window: title too large",
    ),
    (
        "create_window(\"a\")\ncreate_window(\"b\")",
        "create_window: a window is already open",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"x\" * 33)",
        "add_label: id too large",
    ),
    (
        "w = create_window(\"a\")\nw.add_button(\"b\", \"x\" * 4001)",
        "add_button: text too large",
    ),
    (
        "w = create_window(\"a\")\nw.add_dropdown(\"d\", range(0, 100))",
        "add_dropdown: too many items",
    ),
    (
        "w = create_window(\"a\")\nw.add_list(\"l\", [\"x\" * 65, 1])",
        "add_list: item too large",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"a\")\nw.add_button(\"a\")",
        "add_button: id already in use: a",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 64)\nw.add_label(str(i))\nend for",
        "add_label: too many widgets in the window",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 32)\nw.add_checkbox(str(i))\nend for",
        "add_checkbox: too many inputs in the window",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 3)\nw.add_textarea(str(i))\nend for\nw.add_input(\"i\")",
        "add_input: too much input text in the window",
    ),
    (
        "w = create_window(\"a\")\nw.add_dropdown(\"d\", [\"a\"], 1)",
        "add_dropdown: invalid value",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 3)\nw.add_label(str(i), \"x\" * 4000)\nend for",
        "add_label: too much text in the window",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 4)\nw.add_list(str(i), [\"\"] * 100)\nend for",
        "add_list: too many rows in the window",
    ),
    (
        "w = create_window(\"a\")\nl = w.add_label(\"l\")\nl.remove\nl.set_text(\"x\" * 4001)",
        "set_text: text too large",
    ),
    (
        "w = create_window(\"a\")\nw.add_input(\"i\").set_text(\"x\")",
        "set_text: widget has no text",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 1)\nw.add_label(str(i), \"x\" * 4000)\nend for\nl = w.add_label(\"l\", \"x\" * 4000)\nl.set_text(\"x\" * 4000)\nw.add_label(\"m\").set_text(\"x\")",
        "set_text: too much text in the window",
    ),
    (
        "w = create_window(\"a\")\nw.add_button(\"b\").set_value(1)",
        "set_value: widget has no value",
    ),
    (
        "w = create_window(\"a\")\nw.add_list(\"l\", [\"a\", \"b\"]).set_value(1.5)",
        "set_value: invalid value",
    ),
    (
        "w = create_window(\"a\")\nw.add_input(\"i\").set_value(1)",
        "set_value: invalid value",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"l\").set_items([])",
        "set_items: widget has no items",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"l\").set_items(range(0, 100))",
        "set_items: too many items",
    ),
    (
        "w = create_window(\"a\")\nfor i in range(0, 2)\nw.add_list(str(i), [\"\"] * 100)\nend for\nw.add_dropdown(\"d\").set_items([\"\"] * 100)\nw.add_list(\"l\").set_items([\"\"] * 100)\nw.add_list(\"m\").set_items([\"\"])",
        "set_items: too many rows in the window",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"l\").set_enabled(0)",
        "set_enabled: widget cannot be disabled",
    ),
    (
        "w = create_window(\"a\")\nw.add_label(\"l\").set_color(\"#000000\")",
        "set_color: widget has no color",
    ),
    (
        "w = create_window(\"a\")\nw.add_button(\"b\").set_color(\"red\")",
        "set_color: invalid color",
    ),
];

const CHILD: &str = "child = function(name, code)
    pc = get_shell.host_computer
    pc.touch(home_dir, name + \".src\")
    pc.File(home_dir + \"/\" + name + \".src\").set_content(code)
    get_shell.build(home_dir + \"/\" + name + \".src\", home_dir)
    return home_dir + \"/\" + name
end function
";

/// A failed list add retains its reserved rows.
const LEAK: &str = "w = create_window(\"a\")
w.add_list(\"one\", [\"x\"] * 100)
w.add_list(\"two\", [\"x\"] * 100)
w.add_label(\"text\", \"x\" * 4000)
w.add_label(\"text2\", \"x\" * 3700)
get_custom_object.w = w
get_shell.launch(child(\"leak\", \"get_custom_object.w.add_list(\"\"leak\"\", [\"\"x\"\" * 64] * 100)\"))
w.add_list(\"three\", [\"\"] * 100)
print(\"three\")
w.add_list(\"four\", [\"\"] * 100)";

const SHARED_WINDOW: &str = "w = create_window(\"parent\")
get_custom_object.w = w
get_shell.launch(child(\"user\", \"print(typeof(get_custom_object.w.add_label(\"\"l\"\")))\" + char(10) + \"create_window(\"\"child\"\")\"))
print(typeof(w.add_label(\"m\")))";

const RETURN_CLOSE: &str =
    "get_shell.launch(child(\"opener\", \"w = create_window(\"\"child\"\")\"))
print(typeof(create_window(\"parent\")))";

const TIMINGS: &str = r#"w = create_window("r")
wait(0.01)
w.show
t = time
print("replace", 1)
d = time - t
print(["replace", d > 0.15 and d < 0.5])
w.close
wait(1.1)
t = time
w = create_window("a")
w.close
w = create_window("b")
d = time - t
print(["create", d > 0.85 and d < 1.6])
for i in range(0, 63)
    l = w.add_label(str(i))
end for
l.remove
t = time
w.add_label("last")
d = time - t
print(["widget", d > 0.7 and d < 1.6])
wait(0.01)
w.show
t = time
wait(0.01)
d = time - t
print(["flush", d > 0.15 and d < 0.5])
t = time
wait(0.01)
d = time - t
print(["idle", d < 0.1])"#;

struct Run;

impl Run {
    fn simulate(program: &str) -> (Option<Exit>, String) {
        let mut simulator = Harness::new(&[(MAIN, program)]);
        let launch = simulator.launch(false, false);
        let exit = simulator.wait_with_advance(launch, STEP).ok();

        (exit, simulator.terminal.print_log.borrow().join("\n"))
    }

    async fn play(port: u16, program: &str) -> (Option<Exit>, String) {
        let mut harness = Harness::new(&[(MAIN, program)]);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await.ok();

        (exit, harness.terminal.print_log.borrow().join("\n"))
    }

    fn with_child(program: &str) -> String {
        format!("{CHILD}{program}")
    }

    fn crash_message(exit: Option<&Exit>) -> Option<&str> {
        match exit {
            Some(Exit::Crash { message, .. }) => Some(message),
            _ => None,
        }
    }
}

#[test]
fn should_return_the_values_and_strings_of_the_game_from_window_intrinsics() {
    let simulator = Run::simulate(RETURNS);
    let mut game = None;
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        *game_ref = Some(Run::play(port, RETURNS).await);
    });

    let expectation = (Some(Exit::Completion), RESULT_LINES.join("\n"));

    assert_eq!(simulator, expectation);
    assert_eq!(game, Some(expectation));
}

#[test]
fn should_fail_window_intrinsics_with_the_game_errors() {
    let simulator: Vec<Option<String>> = CRASHES
        .iter()
        .map(|(program, _)| {
            Run::crash_message(Run::simulate(program).0.as_ref()).map(str::to_owned)
        })
        .collect();
    let mut game = Vec::new();
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for (program, _) in CRASHES {
            let (exit, _) = Run::play(port, program).await;

            game_ref.push(Run::crash_message(exit.as_ref()).map(str::to_owned));
        }
    });

    let expected_simulator: Vec<Option<String>> = CRASHES
        .iter()
        .map(|(_, message)| Some((*message).to_owned()))
        .collect();
    // Grey Hack's terminal starts every runtime failure with "Runtime Error: ".
    let expected_game: Vec<Option<String>> = CRASHES
        .iter()
        .map(|(_, message)| Some(format!("Runtime Error: {message}")))
        .collect();

    assert_eq!(simulator, expected_simulator);
    assert_eq!(game, expected_game);
}

#[test]
fn should_share_one_window_and_its_reservations_along_the_launch_chain() {
    let programs = [Run::with_child(LEAK), Run::with_child(SHARED_WINDOW)];
    let simulator: Vec<(Option<Exit>, String)> = programs
        .iter()
        .map(|program| Run::simulate(program))
        .collect();
    let mut game = Vec::new();
    let game_ref = &mut game;
    let game_programs = programs.clone();

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for program in &game_programs {
            game_ref.push(Run::play(port, program).await);
        }
    });

    for runs in [&simulator, &game] {
        let (leak_exit, leak_output) = &runs[0];
        let (sharing_exit, sharing_output) = &runs[1];

        assert!(
            leak_output.contains("add_list: too much text in the window")
                && leak_output.contains("\nthree"),
            "{leak_output}"
        );
        assert!(
            Run::crash_message(leak_exit.as_ref())
                .is_some_and(|message| message.ends_with("add_list: too many rows in the window")),
            "{leak_exit:?}"
        );
        assert_eq!(sharing_exit, &Some(Exit::Completion));
        assert!(
            sharing_output.starts_with("widget\n")
                && sharing_output.contains("create_window: a window is already open")
                && sharing_output.ends_with("\nwidget"),
            "{sharing_output}"
        );
    }
}

#[test]
fn should_close_a_launched_programs_window_when_it_returns_in_the_game() {
    let program = Run::with_child(RETURN_CLOSE);
    let simulator = Run::simulate(&program);
    let mut game = None;
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        *game_ref = Some(Run::play(port, &program).await);
    });

    let expectation = (Some(Exit::Completion), "window".to_owned());

    assert_eq!(simulator, expectation);
    assert_eq!(game, Some(expectation));
}

#[test]
fn should_throttle_creates_widgets_and_flushes_like_the_game() {
    let simulator = Run::simulate(TIMINGS);
    let mut game = None;
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        *game_ref = Some(Run::play(port, TIMINGS).await);
    });

    let expectation = (
        Some(Exit::Completion),
        [
            "replace",
            "[\"replace\", 1]",
            "[\"create\", 1]",
            "[\"widget\", 1]",
            "[\"flush\", 1]",
            "[\"idle\", 1]",
        ]
        .join("\n"),
    );

    assert_eq!(simulator, expectation);
    assert_eq!(game, Some(expectation));
}

const REFUSALS: &str = "w = create_window(\"refusals\")
w.add_button(\"ok\")
w.add_button(\"off\").set_enabled(0)
w.add_button(\"hid\").set_visible(0)
col = w.add_column(\"col\")
col.add_button(\"inner\")
col.set_visible(0)
w.add_input(\"i\")
w.add_checkbox(\"cb\")
gone = w.add_button(\"gone\")
w.show
gone.remove
for n in range(1, 4)
	e = w.wait_event
	print([e.type, e.id])
end for";

const UNSHOWN: &str = "w = create_window(\"unshown\")
w.add_button(\"b\")
wait(1)
print(w.poll_event == null)
w.show
e = w.wait_event
print([e.type, e.id])";

/// `AppLauncher` retains at most 16 events.
const QUEUE: &str = "w = create_window(\"queue\")
w.add_input(\"n\")
w.show
wait(1)
r = []
for k in range(1, 16)
	r.push(w.wait_event.values.n)
end for
wait(0.2)
r.push(w.poll_event == null)
print(r)";

/// `TakeEvent` reads valid values from program state.
const VALUES: &str = "w = create_window(\"values\")
w.add_checkbox(\"cb\")
w.add_dropdown(\"d\", [\"a\", \"b\"])
w.add_list(\"l\", [\"a\", \"b\"])
w.add_input(\"in\", \"start\")
w.add_textarea(\"t\")
w.add_button(\"b\")
w.show
print(w.wait_event.values)
print(w.wait_event.values)";

/// Removing a widget frees its dictionary position for the next add.
const ORDER: &str = "w = create_window(\"order\")
w.add_input(\"a\")
b = w.add_input(\"b\")
w.add_input(\"c\")
b.remove
w.add_input(\"d\")
w.add_input(\"b\", \"again\")
w.show
print(w.wait_event.values)";

const CLOSE: &str = "w = create_window(\"close\")
w.add_button(\"b\")
w.show
e = w.wait_event
print([e.type, e.id, e.values, w.wait_event, w.poll_event, w.show])";

/// `poll_event` requests at most one event per 100 ms.
const POLL: &str = "w = create_window(\"poll\")
w.add_button(\"b\")
w.show
wait(1)
a = w.poll_event
b = w.poll_event
wait(0.15)
c = w.poll_event
print([a.type, b, c.type])";

const MODEL: &str = "w = create_window(\"Login\", 9999, 0/0)
w.add_label(\"hello\", \"Welcome\")
r = w.add_row(\"row\")
r.add_input(\"user\", \"bob\")
r.add_input(\"pass\", \"\", 1)
r.add_button(\"go\", \"Go\").set_color(\"#FF0000\")
c = w.add_column(\"col\")
c.add_checkbox(\"keep\", \"Keep\", 1)
c.add_dropdown(\"mode\", [\"a\", \"b\"], 1)
w.add_list(\"pick\", [\"x\", \"y\"], 1, 50)
w.add_textarea(\"notes\", \"n\", 2)
w.add_progress(\"p\", 0.5)
w.show
wait(0.5)
w.add_label(\"late\", \"later\").set_visible(0)
c.remove
wait(0.5)";

const MODEL_DUMP: &str = r##"window 1 "Login" 1600×120 shown at 0.00 s, closed at 0.00 s by the program (program runtime)
  label     hello      "Welcome"
  row       row
    input     user       value "bob"
    password  pass       value ""
    button    go         "Go"  color #FF0000
  list      pick       ["x", "y"]  value 1
  textarea  notes      value "n"
  progress  p          value 0.5
  label     late       "later"  hidden
page events:    none
"##;

type PageEvent<'a> = (
    PageTrigger,
    GuiEventKind,
    Option<&'static str>,
    &'a [(&'a str, &'a str)],
);

type ScriptedEvent = (
    PageTrigger,
    GuiEventKind,
    Option<&'static str>,
    Vec<(String, String)>,
);

struct EventCase {
    code: &'static str,
    events: Vec<ScriptedEvent>,
}

impl EventCase {
    fn new(code: &'static str, events: &[PageEvent<'_>]) -> Self {
        Self {
            code,
            events: events
                .iter()
                .map(|(trigger, kind, id, values)| {
                    (
                        *trigger,
                        *kind,
                        *id,
                        values
                            .iter()
                            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                            .collect(),
                    )
                })
                .collect(),
        }
    }

    fn create_all() -> Vec<Self> {
        use GuiEventKind::{Change, Click, Close, Submit};
        use PageTrigger::{Create, Show};

        let queue = Self {
            code: QUEUE,
            events: (1..=17)
                .map(|n| {
                    (
                        Show,
                        Submit,
                        Some("n"),
                        vec![("n".to_owned(), n.to_string())],
                    )
                })
                .collect(),
        };

        vec![
            Self::new(
                REFUSALS,
                &[
                    (Show, Click, Some("off"), &[]),
                    (Show, Click, Some("hid"), &[]),
                    (Show, Click, Some("inner"), &[]),
                    (Show, Click, Some("i"), &[]),
                    (Show, Submit, Some("ok"), &[]),
                    (Show, Change, Some("ok"), &[]),
                    (Show, Change, Some("i"), &[]),
                    (Show, Submit, Some("cb"), &[]),
                    (Show, Click, Some("gone"), &[]),
                    (Show, Click, Some("missing"), &[]),
                    (Show, Submit, Some("i"), &[("i", "typed")]),
                    (Show, Change, Some("cb"), &[("cb", "1")]),
                    (Show, Click, Some("ok"), &[]),
                    (Show, Close, None, &[]),
                ],
            ),
            Self::new(
                UNSHOWN,
                &[(Create, Click, Some("b"), &[]), (Show, Close, None, &[])],
            ),
            queue,
            Self::new(
                VALUES,
                &[
                    (
                        Show,
                        Click,
                        Some("b"),
                        &[
                            ("cb", "2"),
                            ("d", "+1"),
                            ("l", "-2"),
                            ("in", "a\nb"),
                            ("t", "ok"),
                            ("b", "x"),
                            ("zz", "1"),
                        ],
                    ),
                    (
                        Show,
                        Click,
                        Some("b"),
                        &[("cb", "1"), ("d", "1"), ("l", "1"), ("in", "bob")],
                    ),
                ],
            ),
            Self::new(ORDER, &[(Show, Close, None, &[("b", "x")])]),
            Self::new(CLOSE, &[(Show, Close, None, &[("b", "x")])]),
            Self::new(
                POLL,
                &[(Show, Click, Some("b"), &[]), (Show, Click, Some("b"), &[])],
            ),
        ]
    }

    fn create_page(&self) -> Rc<ScriptPage> {
        let page = Rc::new(ScriptPage::default());

        for (trigger, kind, id, values) in &self.events {
            let values: Vec<(&str, &str)> = values
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect();

            page.send_on(*trigger, *kind, *id, &values);
        }

        page
    }
}

const EVENT_OUTPUTS: [&str; 7] = [
    "[\"submit\", \"i\"]\n[\"change\", \"cb\"]\n[\"click\", \"ok\"]\n[\"close\", null]",
    "1\n[\"close\", null]",
    "[\"1\", \"2\", \"3\", \"4\", \"5\", \"6\", \"7\", \"8\", \"9\", \"10\", \"11\", \"12\", \"13\", \"14\", \"15\", \"16\", 1]",
    "{\"cb\": 0, \"d\": 0, \"l\": -1, \"in\": \"start\", \"t\": \"ok\"}\n{\"cb\": 1, \"d\": 1, \"l\": 1, \"in\": \"bob\", \"t\": \"ok\"}",
    "{\"a\": \"\", \"d\": \"\", \"c\": \"\", \"b\": \"x\"}",
    "[\"close\", null, {}, null, null, null]",
    "[\"click\", null, \"click\"]",
];

#[test]
fn should_take_and_refuse_the_pages_events_as_the_game() {
    let simulator: Vec<GuiRun> = EventCase::create_all()
        .iter()
        .map(|case| GuiParity::simulate(case.code, &case.create_page()))
        .collect();

    let outputs: Vec<(&str, Option<&str>)> = simulator
        .iter()
        .map(|run| (run.output.as_str(), run.error.as_deref()))
        .collect();
    let reference: Vec<(&str, Option<&str>)> =
        EVENT_OUTPUTS.iter().map(|output| (*output, None)).collect();

    assert_eq!(outputs, reference);

    let mut game = Vec::new();
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for case in EventCase::create_all() {
            game_ref.push(GuiParity::play(port, case.code, &case.create_page()).await);
        }
    });

    for (game_run, simulator_run) in game.iter().zip(&simulator) {
        assert_eq!(
            (game_run.output.as_str(), game_run.error.as_deref()),
            (simulator_run.output.as_str(), None)
        );
    }
}

#[test]
fn should_send_the_games_window_ops_to_the_page_and_show_its_model() {
    let simulator = GuiParity::simulate(MODEL, &Rc::new(ScriptPage::default()));
    let mut game = None;
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        *game_ref = Some(GuiParity::play(port, MODEL, &Rc::new(ScriptPage::default())).await);
    });

    let game = game.expect("the game ran the program");
    let windows = GuiParity::show(&game.ops);

    assert_eq!(simulator.error, None);
    assert_eq!(game.error, None);
    assert_eq!(game.ops, simulator.ops);
    assert!(matches!(
        game.ops.last(),
        Some(GuiOp::CloseWindow { window: 1 })
    ));
    assert_eq!(windows, [MODEL_DUMP]);
}

/// A tray-icon click toggles the panel; later runs reuse the game session.
#[test]
fn should_report_a_program_waiting_for_a_window_event_as_waiting_for_input() {
    const WAIT_EVENT: &str = "w = create_window(\"wait\")\nw.show\nw.wait_event";
    const RUN_COUNT: usize = 2;

    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut panels = Vec::new();

        for _ in 0..RUN_COUNT {
            let mut options = ContextOptions::new(WAIT_EVENT, "/project/wait.src", "/project");

            options.debug_mode = false;
            options.program_name = PROGRAM_NAME.to_owned();

            let context = hook.create_context(options).await.expect("a context");
            let mut events = context.events();

            tokio::time::sleep(Duration::from_secs(2)).await;

            let open = client.open_hook_panel().await.expect("a state");
            let closed = client.open_hook_panel().await.expect("a state");

            context.dispose().await.expect("the stop is sent");
            wait_for_disposal(&mut events).await;
            panels.push((open, closed));
        }

        hook.shutdown().await;

        for (open, closed) in &panels {
            assert_eq!(open.jobs.len(), 1, "{open:?}");
            assert!(
                open.jobs[0].starts_with(&format!("{PROGRAM_NAME} · Waiting for input · ")),
                "{open:?}"
            );
            assert!(closed.panel.is_empty(), "{closed:?}");
        }
    });
}

/// `wait(0.5)` ends a slice, so the label change runs in the final slice.
const LAST_SLICE: &str = "w = create_window(\"P\", 300, 150)
l = w.add_label(\"l\", \"start\")
w.show
wait(0.5)
l.set_text(\"final\")
";

#[test]
fn should_send_window_changes_only_when_the_game_does() {
    // A print only queues its line; a close drops the unsent changes; a program's end sends them, then closes.
    let child = LAST_SLICE
        .trim_end()
        .replace('"', "\"\"")
        .replace('\n', "\" + char(10) + \"");
    let cases = [
        (
            format!("{LAST_SLICE}print \"between\"\nw.close"),
            "runtime",
            "start",
        ),
        (format!("{LAST_SLICE}w.close"), "runtime", "start"),
        (format!("{LAST_SLICE}print \"between\""), "runtime", "final"),
        (LAST_SLICE.to_owned(), "runtime", "final"),
        (
            format!("{CHILD}get_shell.launch(child(\"pending\", \"{child}\"))"),
            "pending",
            "final",
        ),
    ];
    let simulator: Vec<GuiRun> = cases
        .iter()
        .map(|(program, _, _)| GuiParity::simulate(program, &Rc::new(ScriptPage::default())))
        .collect();
    let mut game = Vec::new();
    let game_ref = &mut game;
    let programs: Vec<String> = cases
        .iter()
        .map(|(program, _, _)| program.clone())
        .collect();

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for program in &programs {
            game_ref.push(GuiParity::play(port, program, &Rc::new(ScriptPage::default())).await);
        }
    });

    for ((_, name, text), (simulator, game)) in cases.iter().zip(simulator.iter().zip(&game)) {
        let dump = format!(
            "window 1 \"P\" 300×150 shown at 0.00 s, closed at 0.00 s by the program (program {name})\n  label     l          \"{text}\"\npage events:    none\n"
        );

        assert_eq!(GuiParity::show(&simulator.ops), [dump.as_str()]);
        assert_eq!(game.ops, simulator.ops);
        assert_eq!(game.output, simulator.output);
    }
}

#[test]
fn should_send_the_windows_changes_and_lines_when_the_program_pauses() {
    let code = "w = create_window(\"Paused\", 300, 200)\nw.add_button(\"ok\", \"OK\")\nw.show\nprint(\"shown\")\nmarker = 1\ne = w.wait_event";

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let page = Rc::new(ScriptPage::default());
        let mut harness = Harness::new(&[(MAIN, code)]);
        let _server = PageGuiServer::serve(
            &harness.page(),
            &harness.scheduler(),
            Rc::clone(&page) as Rc<dyn GuiHost>,
        );

        set_breakpoints_on_io(&mut harness, vec![create_breakpoint(5)]).await;

        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        let delivery = {
            let page = Rc::clone(&page);
            let print_log = Rc::clone(&harness.terminal.print_log);

            std::future::poll_fn(move |_| {
                if page.ops().contains(&GuiOp::ShowWindow { window: 1 })
                    && *print_log.borrow() == ["shown"]
                {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
        };

        harness.wait_on_io(delivery, RUN_TIME).await;
        harness.editor.send(&Terminate {}).expect("sent");

        assert_eq!(harness.stop_lines(), [Some(5)]);
        assert_eq!(
            harness.wait_on_io(launch.as_mut(), RUN_TIME).await,
            Ok(Exit::Termination)
        );
    });
}
