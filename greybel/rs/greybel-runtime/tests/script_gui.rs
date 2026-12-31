use std::borrow::Cow;
use std::collections::BTreeMap;
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use duplex_provider::ProviderChannel;
use greybel_io::{CensorMode, GuiEventKind, GuiHost, GuiInbox, GuiOp};
use greybel_io_web::PageGuiServer;
use greybel_io_web::protocol::provider::{GuiEvent, Page};
use greybel_test_support::memory::Memory;

use crate::support::editor::{Exit, Launch, StreamingMode, Terminate};
use crate::support::runtime::set_breakpoints;
use crate::support::script_page::{PageTrigger, ScriptPage};
use crate::support::{Harness, MAIN, create_mock_launch};

const BREAKPOINT_PROGRAM: &str = "w = create_window(\"Paused\", 300, 200)
w.add_button(\"ok\", \"OK\")
w.show
print(\"shown\")
marker = 1
e = w.wait_event";

const STEP: Duration = Duration::from_millis(50);

const CLICK: &str = "w = create_window(\"T\")
w.add_button(\"b\")
w.show
e = w.wait_event
print([e.type, e.id])";

fn run(
    code: &str,
    launch: &Launch<'static>,
    page: Rc<dyn GuiHost>,
) -> (Result<Exit, String>, String) {
    let mut harness = Harness::new(&[(MAIN, code)]);
    let _server = PageGuiServer::serve(&harness.page(), &harness.scheduler(), page);
    let exit = harness.send_launch(launch);
    let exit = harness.wait_with_advance(exit, STEP);

    (
        exit.map_err(|error| format!("{error:?}")),
        harness.terminal.print_log.borrow().join("\n"),
    )
}

#[test]
fn should_respond_to_the_programs_window_with_the_pages_events() {
    let page = Rc::new(ScriptPage::default());

    page.send_on(PageTrigger::Show, GuiEventKind::Click, Some("b"), &[]);

    let outcome = run(
        CLICK,
        &create_mock_launch(false, false),
        Rc::clone(&page) as Rc<dyn GuiHost>,
    );

    assert_eq!(
        outcome,
        (Ok(Exit::Completion), "[\"click\", \"b\"]".to_owned())
    );

    let ops = page.ops();

    assert!(
        matches!(ops.first(), Some(GuiOp::CreateWindow { window: 1, title, .. }) if title == "T")
    );
    assert!(ops.contains(&GuiOp::ShowWindow { window: 1 }));
    assert_eq!(ops.last(), Some(&GuiOp::CloseWindow { window: 1 }));
}

#[test]
fn should_censor_the_pages_windows_by_the_launchs_streaming_modes() {
    let page = Rc::new(ScriptPage::default());
    let launch = Launch {
        streaming: Some(vec![StreamingMode::Ip, StreamingMode::Bank].into()),
        key_release_delay: None,
        ..create_mock_launch(false, false)
    };

    page.send_on(PageTrigger::Show, GuiEventKind::Click, Some("b"), &[]);

    let (exit, _) = run(CLICK, &launch, Rc::clone(&page) as Rc<dyn GuiHost>);
    let censors = page.censors();

    assert_eq!(exit, Ok(Exit::Completion));
    assert!(!censors.is_empty());
    assert!(
        censors
            .iter()
            .all(|censor| censor == &[CensorMode::Ip, CensorMode::Bank])
    );
}

#[test]
fn should_send_uncensored_windows_without_streaming_modes() {
    let page = Rc::new(ScriptPage::default());

    page.send_on(PageTrigger::Show, GuiEventKind::Click, Some("b"), &[]);

    let (exit, _) = run(
        CLICK,
        &create_mock_launch(false, false),
        Rc::clone(&page) as Rc<dyn GuiHost>,
    );

    assert_eq!(exit, Ok(Exit::Completion));
    assert!(page.censors().iter().all(Vec::is_empty));
}

struct RawPage {
    channel: ProviderChannel<Page, Memory>,
    inbox: Rc<GuiInbox>,
}

impl GuiHost for RawPage {
    fn apply(&self, ops: Vec<GuiOp>, _censor: &[CensorMode]) {
        if !ops.contains(&GuiOp::ShowWindow { window: 1 }) {
            return;
        }

        for id in ["x".repeat(33), "b".to_owned()] {
            let _ = self.channel.send(&GuiEvent {
                window: 1,
                id: Some(Cow::Owned(id)),
                kind: GuiEventKind::Click,
                values: BTreeMap::new(),
            });
        }
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

#[test]
fn should_drop_page_events_outside_the_games_limits() {
    const TWO_EVENTS: &str = "w = create_window(\"T\")
w.add_button(\"b\")
w.show
e = w.wait_event
print([e.type, e.id])
wait(1)
print(w.poll_event)";

    let mut harness = Harness::new(&[(MAIN, TWO_EVENTS)]);
    let page = Rc::new(RawPage {
        channel: harness.page(),
        inbox: Rc::default(),
    });
    let _server = PageGuiServer::serve(&harness.page(), &harness.scheduler(), page);
    let exit = harness.send_launch(&create_mock_launch(false, false));
    let exit = harness.wait_with_advance(exit, STEP);

    assert_eq!(exit.ok(), Some(Exit::Completion));
    assert_eq!(
        harness.terminal.print_log.borrow().join("\n"),
        "[\"click\", \"b\"]\nnull"
    );
}

#[test]
fn should_deliver_events_before_the_programs_counted_read() {
    const READS: &str = "w = create_window(\"T\")
w.add_button(\"b\")
w.show
print(w.poll_event)
wait(0.2)
e = w.wait_event
print([e.type, e.id])";

    for gui_reads in [Some(true), None] {
        let page = Rc::new(ScriptPage::default());

        page.click_on_read(2, 1, "b");
        if gui_reads.is_none() {
            page.send_on(PageTrigger::Show, GuiEventKind::Click, Some("b"), &[]);
        }

        let launch = Launch {
            gui_reads,
            ..create_mock_launch(false, false)
        };
        let (exit, output) = run(READS, &launch, Rc::clone(&page) as Rc<dyn GuiHost>);

        match gui_reads {
            Some(_) => {
                assert_eq!(
                    (exit, output.as_str()),
                    (Ok(Exit::Completion), "null\n[\"click\", \"b\"]")
                );
                assert_eq!(page.reads(), [1, 2]);
            }
            None => {
                assert_eq!(exit, Ok(Exit::Completion));
                assert_eq!(page.reads(), Vec::<u32>::new());
            }
        }
    }
}

#[test]
fn should_send_a_label_change_of_the_last_slice_only_without_a_close() {
    const LAST_SLICE: &str = "w = create_window(\"P\")
l = w.add_label(\"l\", \"start\")
w.show
wait(0.5)
l.set_text(\"final\")
";
    const LAUNCH: &str = "pc = get_shell.host_computer
pc.touch(home_dir, \"child.src\")
pc.File(home_dir + \"/child.src\").set_content(";

    let child = LAST_SLICE
        .trim_end()
        .replace('"', "\"\"")
        .replace('\n', "\" + char(10) + \"");
    let launch = format!(
        "{LAUNCH}\"{child}\")\nget_shell.build(home_dir + \"/child.src\", home_dir)\nget_shell.launch(home_dir + \"/child\")"
    );

    for (code, expect_final_change) in [
        (format!("{LAST_SLICE}print \"between\"\nw.close"), false),
        (format!("{LAST_SLICE}w.close"), false),
        (format!("{LAST_SLICE}print \"between\""), true),
        (LAST_SLICE.to_owned(), true),
        (launch, true),
    ] {
        let page = Rc::new(ScriptPage::default());
        let (exit, _) = run(
            &code,
            &create_mock_launch(false, false),
            Rc::clone(&page) as Rc<dyn GuiHost>,
        );
        let ops = page.ops();

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            ops.iter().any(
                |op| matches!(op, GuiOp::SetWidget { text: Some(text), .. } if text == "final")
            ),
            expect_final_change,
            "{code}"
        );
        assert_eq!(
            ops.last(),
            Some(&GuiOp::CloseWindow { window: 1 }),
            "{code}"
        );
    }
}

#[test]
fn should_terminate_a_loop_of_natives_that_return_at_once() {
    // A closed window's `wait_event` and `poll_event` return `null` at once, as in Grey Hack.
    for body in ["w.wait_event", "w.poll_event", "get_shell", "i = 1"] {
        let page = Rc::new(ScriptPage::default());
        let mut harness = Harness::new(&[(
            MAIN,
            &format!("w = create_window(\"T\")\nw.show\nwhile true\n  {body}\nend while"),
        )]);
        let _server = PageGuiServer::serve(
            &harness.page(),
            &harness.scheduler(),
            Rc::clone(&page) as Rc<dyn GuiHost>,
        );

        page.send_on(PageTrigger::Show, GuiEventKind::Close, None, &[]);

        let mut launch = pin!(harness.send_launch(&create_mock_launch(false, false)));

        harness.run_for(20);
        harness.editor.send(&Terminate {}).expect("sent");

        assert_eq!(
            harness.wait(launch.as_mut()),
            Ok(Exit::Termination),
            "{body}"
        );
    }
}

#[test]
fn should_send_the_windows_changes_and_lines_when_the_program_pauses() {
    let page = Rc::new(ScriptPage::default());
    let mut harness = Harness::new(&[(MAIN, BREAKPOINT_PROGRAM)]);
    let _server = PageGuiServer::serve(
        &harness.page(),
        &harness.scheduler(),
        Rc::clone(&page) as Rc<dyn GuiHost>,
    );

    set_breakpoints(&mut harness, MAIN, &[5]);

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);
    harness.run_for(20);

    assert_eq!(harness.stop_lines(), [Some(5)]);
    assert!(
        page.ops().contains(&GuiOp::ShowWindow { window: 1 }),
        "{:?}",
        page.ops()
    );
    assert_eq!(*harness.terminal.print_log.borrow(), ["shown"]);
}
