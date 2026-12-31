use std::rc::Rc;

use greybel_io::{Io, Key, NullIo, PrintOptions, Stdin, TerminalExtension};
use greybel_terminal_extension::{
    Batch, Command, CommandBatch, Response, SceneKind, SceneRectangle, SnapshotSection,
    TerminalSize,
};

use crate::support::extension_io::ExtensionIo;
use crate::support::snapshot_view::SnapshotView;
use crate::support::stdout_buffer::ManualClock;
use crate::support::terminal_extension::{KeyQueue, TransactionTerminal};

const HELLO: Command = Command::Hello {
    request: 1,
    version: 1,
};

#[test]
fn should_subtract_the_region_and_its_bar_from_text_size() {
    let io = TerminalExtension::attach(
        Io::new(Rc::new(NullIo), Rc::new(NullIo)),
        TerminalSize::new(1000, 600),
        Rc::new(ManualClock::default()),
    );

    io.stdout.print(
        &CommandBatch::write_commands(&[
            Command::Palette {
                first: 0,
                colors: vec![0xffff_ffff],
            },
            Command::Scene {
                kind: SceneKind::Flat,
                area: SceneRectangle {
                    x: 0.0,
                    y: 0.0,
                    width: 256,
                    height: 128,
                },
                scale: 2.0,
                background: 0xff,
            },
            Command::Show,
        ]),
        PrintOptions::default(),
    );

    assert_eq!(
        ExtensionIo::send_request(&io, &[Command::Size { request: 1 }])
            .map(|line| ExtensionIo::read_response(&line)),
        Some(Response::Size {
            request: 1,
            width: 1000,
            height: 600,
        })
    );
    assert_eq!(
        ExtensionIo::send_request(&io, &[Command::TextSize { request: 2 }])
            .map(|line| ExtensionIo::read_response(&line)),
        Some(Response::Size {
            request: 2,
            width: 1000,
            height: 328,
        })
    );
}

#[test]
fn should_respond_to_hello_with_a_snapshot_and_write_snapshots_from_then_on() {
    let terminal = TransactionTerminal::new();

    assert_eq!(ExtensionIo::read_input(&terminal.io), None);

    let hello = ExtensionIo::send_request(&terminal.io, &[HELLO]).expect("a response");

    assert!(matches!(
        ExtensionIo::read_response(&hello),
        Response::Snapshot { version: 1, .. }
    ));
    assert_eq!(terminal.poll_key(Key::Char('a')).presses, ["a"]);

    let line = ExtensionIo::read_input(&terminal.io);

    assert_eq!(
        ExtensionIo::read_input(&terminal.io),
        line,
        "an unchanged terminal writes no new snapshot"
    );
    assert_eq!(terminal.poll_key(Key::Left).presses, ["a", "LeftArrow"]);
}

#[test]
fn should_show_a_prompt_without_a_request_and_end_the_snapshots() {
    let io = ExtensionIo::create();

    ExtensionIo::send_request(&io, &[HELLO]);

    assert_eq!(io.stdin.respond_to_prompt("Name? "), None);
    assert_eq!(ExtensionIo::read_input(&io), None);
}

#[test]
fn should_respond_to_a_line_without_a_request_with_an_error() {
    let io = ExtensionIo::create();
    let line = ExtensionIo::send_request(&io, &[Command::Show]).expect("a response");

    assert_eq!(
        ExtensionIo::read_response(&line),
        Response::Error {
            message: "the prompt's line has no request".to_owned()
        }
    );
}

#[test]
fn should_report_failures_in_snapshots() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.print(&CommandBatch::write_commands(&[Command::Show]));

    let line = ExtensionIo::read_input(&terminal.io).expect("a snapshot");

    assert_eq!(SnapshotView::read(&line).failures, [27]);
}

#[test]
fn should_record_keys_as_key_codes_and_skip_keys_poll_input_never_returns() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.keys.active_keys.borrow_mut().push(Key::F(15));

    let first = terminal.poll_key(Key::Left);
    let second = terminal.poll_key(Key::Shift(greybel_io::Side::Left));
    let third = terminal.poll_key(Key::Char(' '));

    assert_eq!(first.presses, ["LeftArrow"]);
    assert_eq!(second, first);
    assert_eq!(third.presses, ["LeftArrow", " "]);
    assert_eq!(third.active_keys, ["F15"]);
}

#[test]
fn should_report_every_active_key_in_press_order() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    terminal.keys.active_keys.borrow_mut().push(Key::Char('w'));

    let first = terminal.poll_key(Key::Char('w'));

    terminal.keys.active_keys.borrow_mut().push(Key::Left);

    let second = terminal.poll_key(Key::Left);

    assert_eq!(first.active_keys, ["w"]);
    assert_eq!(second.active_keys, ["w", "LeftArrow"]);
}

#[test]
fn should_push_the_sections_snapshot_sections_turns_on_at_once() {
    let terminal = TransactionTerminal::new();

    ExtensionIo::send_request(&terminal.io, &[HELLO]);
    ExtensionIo::read_input(&terminal.io);
    terminal.print(&CommandBatch::write_commands(&[
        Command::SetSnapshotSections {
            sections: vec![SnapshotSection::Terminal, SnapshotSection::Stats],
        },
    ]));

    let line = ExtensionIo::read_input(&terminal.io).expect("a snapshot");

    assert_eq!(SnapshotView::read(&line).sections, ["terminal", "stats"]);
    assert_eq!(
        terminal.poll_key(Key::Char('a')).sections,
        ["terminal", "stats"]
    );

    ExtensionIo::send_request(&terminal.io, &[HELLO]);

    assert_eq!(
        terminal.poll_key(Key::Char('b')).presses,
        ["a", "b"],
        "Hello turns every section on"
    );
}

#[test]
fn should_respond_to_a_program_at_the_minor_of_its_request_lines() {
    let keys = Rc::new(KeyQueue::default());
    let io = TerminalExtension::with_newest_minor(
        TerminalSize::new(1000, 600),
        Rc::new(ManualClock::default()),
        1,
    )
    .wrap(Io::new(Rc::new(NullIo), Rc::clone(&keys) as Rc<dyn Stdin>));
    let send_hello = |minor| {
        io.stdin
            .respond_to_prompt(&CommandBatch::write_prompt(
                &Batch::write(minor, &[0, 0, 1], "0,1,1", ""),
                "Press any key",
            ))
            .expect("a response")
    };

    for minor in [0, 1, 0] {
        let response = send_hello(minor);

        keys.keys.borrow_mut().push_back(Key::Char('a'));

        let snapshot = ExtensionIo::read_input(&io).expect("a snapshot");

        assert_eq!(CommandBatch::read_minor(&response), Some(minor));
        assert_eq!(CommandBatch::read_minor(&snapshot), Some(minor));
    }

    let response = send_hello(2);

    assert_eq!(CommandBatch::read_minor(&response), Some(0));
    assert_eq!(
        CommandBatch::read_response(&response),
        Some(Ok(Response::Error {
            message: "terminal extension: command 0: the line is written with terminal-extension 1.2; this terminal reads up to 1.1".to_owned(),
        }))
    );
}
