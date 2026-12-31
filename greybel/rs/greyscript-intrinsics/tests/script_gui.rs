use greybel_io::{GuiEventKind, GuiOp};

use crate::support::gui::GuiHarness;

const CHILD: &str = "child = function(name, code)
    pc = get_shell.host_computer
    pc.touch(home_dir, name + \".src\")
    pc.File(home_dir + \"/\" + name + \".src\").set_content(code)
    get_shell.build(home_dir + \"/\" + name + \".src\", home_dir)
    return home_dir + \"/\" + name
end function
";

#[test]
fn should_return_null_or_the_arguments_string_as_the_game() {
    let code = r#"
w = create_window("T")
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
p = w.add_progress("p", 0.25)
d = w.add_dropdown("d", ["a", "b"], 1)
print([i.get_value, c.get_value, p.get_value, d.get_value, w.add_list("ls").get_value])
print([w.show, w.show, remove_widget(w), close_window(l), l.remove, l.set_text("y"), l.remove])
print([w.close, w.close, w.add_label("z"), w.poll_event, w.wait_event, i.get_value])
"#;

    let (output, error) = GuiHarness::run_code(code);

    assert_eq!(error, None);
    assert_eq!(
        output,
        [
            "[\"window\", \"create_window: Invalid arguments\", \"create_window: Invalid arguments\"]",
            "[\"add_label: Invalid arguments\", \"add_label: Invalid arguments\", \"add_label: Invalid arguments\", \"add_input: Invalid arguments\"]",
            "[\"add_input: Invalid arguments\", null, null]",
            "[\"add_dropdown: Invalid arguments\", \"add_list: Invalid arguments\", \"add_textarea: Invalid arguments\"]",
            "[\"add_dropdown: Invalid arguments\", \"add_list: Invalid arguments\"]",
            "[\"add_checkbox: Invalid arguments\", \"add_progress: Invalid arguments\", \"add_input: Invalid arguments\"]",
            "[\"widget\", \"container\", \"widget\"]",
            "[\"set_text: Invalid arguments\", 1, null, \"set_enabled: Invalid arguments\", \"set_visible: Invalid arguments\"]",
            "[\"set_color: Invalid arguments\", \"set_items: Invalid arguments\", null, null, null]",
            "[\"abc\", 1, 0.25, 1, -1]",
            "[1, 1, null, null, 1, null, null]",
            "[1, null, null, null, null, null]",
        ]
        .join("\n")
    );
}

#[test]
fn should_crash_with_the_game_errors() {
    let cases = [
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

    let errors: Vec<(String, Option<String>)> = cases
        .iter()
        .map(|(code, _)| ((*code).to_owned(), GuiHarness::run_code(code).1))
        .collect();
    let target: Vec<(String, Option<String>)> = cases
        .iter()
        .map(|(code, error)| ((*code).to_owned(), Some((*error).to_owned())))
        .collect();

    assert_eq!(errors, target);
}

#[test]
fn should_keep_the_rows_of_a_list_whose_text_failed() {
    let code = format!(
        "{CHILD}
w = create_window(\"a\")
w.add_list(\"one\", [\"x\"] * 100)
w.add_list(\"two\", [\"x\"] * 100)
w.add_label(\"text\", \"x\" * 4000)
w.add_label(\"text2\", \"x\" * 3700)
get_custom_object.w = w
get_shell.launch(child(\"leak\", \"get_custom_object.w.add_list(\"\"leak\"\", [\"\"x\"\" * 64] * 100)\"))
w.add_list(\"three\", [\"\"] * 100)
print(\"three\")
w.add_list(\"four\", [\"\"] * 100)
"
    );

    let (output, error) = GuiHarness::run_code(&code);

    assert!(
        output.contains("add_list: too much text in the window"),
        "{output}"
    );
    assert!(
        output.ends_with(
            "three\n<color=red>Runtime Error: add_list: too many rows in the window [/unknown line 18]</color>\n<color=red>  /unknown:18</color>"
        ),
        "{output}"
    );
    assert_eq!(
        error.as_deref(),
        Some("add_list: too many rows in the window")
    );
}

#[test]
fn should_space_window_creates_a_second_apart_on_the_vm_clock() {
    let code = r#"
t = time
w = create_window("a")
w.close
first = time - t
w = create_window("b")
print([first, time - t])
w.close
wait(1.5)
t = time
w = create_window("c")
print(time - t)
"#;

    let (output, error) = GuiHarness::run_code(code);

    assert_eq!(error, None);
    assert_eq!(output, "[0, 1]\n0");
}

#[test]
fn should_delay_the_65th_widget_add_within_a_second() {
    let code = r#"
w = create_window("a")
t = time
for i in range(0, 63)
    l = w.add_label(str(i))
end for
first = time - t
l.remove
w.add_label("last")
print([first, time - t])
"#;

    let (output, error) = GuiHarness::run_code(code);

    assert_eq!(error, None);
    assert_eq!(output, "[0, 1]");
}

#[test]
fn should_sleep_the_program_to_space_flushes_200_ms_apart() {
    let code = r#"
w = create_window("a")
t = time
wait(0.01)
first = time - t
w.show
t = time
wait(0.01)
second = time - t
t = time
wait(0.01)
print([first, second, time - t])
"#;

    let harness = GuiHarness::default();
    let run = harness.run(code);
    let times: Vec<u128> = run.page.flushes().iter().map(|(time, _)| *time).collect();

    assert_eq!(run.error, None);
    assert_eq!(run.output, "[0.01, 0.2, 0.01]");
    assert_eq!(times, [0, 200, 400]);
}

#[test]
fn should_poll_the_page_for_one_event_at_most_every_100_ms() {
    let harness = GuiHarness::default();

    for id in ["a", "b", "c"] {
        harness
            .page()
            .send_on_show(GuiEventKind::Click, Some(id), &[]);
    }

    let code = r#"
w = create_window("a")
for id in ["a", "b", "c"]
    w.add_button(id)
end for
w.show
wait(0.01)
ids = []
for i in range(0, 2)
    e = w.poll_event
    if e then ids.push(e.id) else ids.push(e)
end for
wait(0.1)
ids.push(w.poll_event.id)
print(ids)
"#;

    let run = harness.run(code);

    assert_eq!(run.error, None);
    assert_eq!(run.output, "[\"a\", null, null, \"b\"]");
}

#[test]
fn should_take_events_with_the_window_values() {
    let harness = GuiHarness::default();

    harness
        .page()
        .send_on_show(GuiEventKind::Click, Some("label"), &[("name", "ignored")]);
    harness.page().send_on_show(
        GuiEventKind::Click,
        Some("ok"),
        &[("name", "Ann"), ("list", "7")],
    );
    harness
        .page()
        .send_on_show(GuiEventKind::Close, None, &[("name", "Bob")]);

    let code = r#"
w = create_window("a")
w.add_label("label")
name = w.add_input("name")
w.add_list("list", ["x", "y"])
w.add_button("ok")
w.show
e = w.wait_event
print([e.type, e.id, e.values, name.get_value])
e = w.wait_event
print([e.type, e.id, e.values, w.show, name.get_value])
"#;

    let run = harness.run(code);

    assert_eq!(run.error, None);
    assert_eq!(
        run.output,
        "[\"click\", \"ok\", {\"name\": \"Ann\", \"list\": -1}, \"Ann\"]\n[\"close\", null, {\"name\": \"Bob\", \"list\": -1}, null, null]"
    );
}

#[test]
fn should_close_a_launched_programs_window_when_it_returns() {
    let code = format!(
        "{CHILD}
path = child(\"opener\", \"w = create_window(\"\"child\"\")\" + char(10) + \"wait(0.3)\")
get_shell.launch(path)
w = create_window(\"parent\")
print(typeof(w))
wait(0.01)
"
    );

    let run = GuiHarness::default().run(&code);
    let closes: Vec<GuiOp> = run
        .page
        .ops()
        .into_iter()
        .filter(|op| matches!(op, GuiOp::CloseWindow { .. }))
        .collect();

    assert_eq!(run.error, None);
    assert_eq!(run.output, "window");
    assert_eq!(
        closes,
        [
            GuiOp::CloseWindow { window: 1 },
            GuiOp::CloseWindow { window: 2 },
        ]
    );
}

#[test]
fn should_share_the_window_along_the_launch_chain() {
    let code = format!(
        "{CHILD}
w = create_window(\"parent\")
get_custom_object.w = w
path = child(\"user\", \"print(typeof(get_custom_object.w.add_label(\"\"l\"\")))\" + char(10) + \"create_window(\"\"child\"\")\")
get_shell.launch(path)
print(typeof(w.add_label(\"m\")))
"
    );

    let (output, error) = GuiHarness::run_code(&code);

    assert_eq!(error, None);
    assert!(
        output.starts_with(
            "widget\n<color=red>Runtime Error: create_window: a window is already open"
        ),
        "{output}"
    );
    assert!(output.ends_with("\nwidget"), "{output}");
}

#[test]
fn should_close_a_crashed_childs_window_and_the_programs_window_at_its_end() {
    let code = format!(
        "{CHILD}
path = child(\"crash\", \"w = create_window(\"\"child\"\")\" + char(10) + \"wait(0.3)\" + char(10) + \"crash = {{}}\" + char(10) + \"crash.missing\")
get_shell.launch(path)
w = create_window(\"parent\")
w.show
wait(0.3)
"
    );

    let run = GuiHarness::default().run(&code);
    let closes: Vec<GuiOp> = run
        .page
        .ops()
        .into_iter()
        .filter(|op| matches!(op, GuiOp::CloseWindow { .. }))
        .collect();

    assert_eq!(run.error, None);
    assert_eq!(
        closes,
        [
            GuiOp::CloseWindow { window: 1 },
            GuiOp::CloseWindow { window: 2 },
        ]
    );
}

#[test]
fn should_close_the_window_when_the_program_crashes() {
    let run =
        GuiHarness::default().run("w = create_window(\"a\")\nwait(0.3)\ncrash = {}\ncrash.missing");

    assert!(run.error.is_some());
    assert_eq!(
        run.page.ops().last(),
        Some(&GuiOp::CloseWindow { window: 1 })
    );
}

#[test]
fn should_refuse_a_window_in_the_ssh_encryption_configuration() {
    let code = r#"
admin = __get_internal_greybel()
router = admin.create_network({"public_ip": "8.8.8.8", "domain": "t.com", "computers": 0})
lan = router.local_ip[:-1]
admin.network("8.8.8.8").add_computer({"name": "web", "lan_ip": lan + "10", "root_password": "toor", "users": {"bob": "pass"}, "services": ["ssh"]})
srv = admin.network("8.8.8.8").computer(lan + "10").shell.host_computer
srv.create_folder("/", "server")
srv.create_folder("/server", "conf")
srv.touch("/server/conf", "sshd.conf")
srv.File("/server/conf/sshd.conf").set_content("{""encryption_enabled"": true, ""path_enc"": ""/server/encode.src"", ""path_dec"": ""/server/decode.bin""}")
srv.touch("/server", "encode.src")
srv.File("/server/encode.src").set_content("print(create_window(""x""))")
get_shell.connect_service("8.8.8.8", 22, "bob", "pass")
"#;

    let (output, error) = GuiHarness::run_code(code);

    assert_eq!(error, None);
    assert!(
        output.contains(
            "Runtime Error: create_window: unable to use this method in encryption configuration"
        ),
        "{output}"
    );
}

#[test]
fn should_sleep_a_replacing_print_and_delay_the_lines_with_the_ops() {
    let code = r#"
w = create_window("a")
wait(0.01)
w.show
print("before")
t = time
print("replace", true)
print(time - t)
"#;

    let run = GuiHarness::default().run(code);
    let times: Vec<u128> = run.page.flushes().iter().map(|(time, _)| *time).collect();

    assert_eq!(run.error, None);
    assert_eq!(run.output, "before\n(clear)\nreplace\n0.19");
    assert_eq!(times[..2], [0, 200]);
}

#[test]
fn should_sleep_after_an_intrinsic_that_sends_the_output() {
    let code = r#"
pc = get_shell.host_computer
pc.touch(home_dir, "a.txt")
w = create_window("a")
wait(0.01)
w.show
t = time
pc.File(home_dir + "/a.txt").copy(home_dir, "b.txt")
print(time - t)
"#;

    let (output, error) = GuiHarness::run_code(code);

    assert_eq!(error, None);
    assert_eq!(output, "0.19");
}
