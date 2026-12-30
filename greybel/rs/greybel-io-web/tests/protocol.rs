use std::borrow::Cow;
use std::collections::BTreeMap;

use greybel_io::{
    CensorMode, Echo, GameFrame, GuiEventDrop, GuiEventKind, GuiOp, GuiWidget, Key, KeyPollResult,
    Output, PrintOptions, Side, TerminalUpdate,
};
use greybel_io_web::protocol::client::{
    ApplyGuiOps, GuiEvent, GuiEventReport, OutputBatch, OutputLimit, PollKey, ProgramStart,
    ReadGuiEvents, ReadKey, ReadLine, ShowScreen, TransactionEnd,
};
use greybel_test_support::binary::{decode, encode_bytes};
use greybel_test_support::editor::io::print;

use crate::support::{keys, read_fixture};

#[test]
fn should_lay_out_the_messages_as_the_fixture() {
    let entries = [
        print("10%", true, false),
        print("20%", true, true),
        Output::Clear,
        print("name: ", false, false),
    ];
    let output = OutputBatch {
        entries: Cow::Borrowed(&entries),
        update: None,
    };
    let read_line = ReadLine {
        prompt: Cow::Borrowed("password: "),
        echo: Echo::Masked,
    };
    let read_key = ReadKey {
        prompt: Cow::Borrowed(""),
    };
    let encoded_messages = [
        encode_bytes(&output),
        encode_bytes(&read_line),
        encode_bytes(&read_key),
    ];

    assert_eq!(
        encoded_messages,
        [
            read_fixture(&["output"]),
            read_fixture(&["readLine"]),
            read_fixture(&["readKey"])
        ]
    );
}

#[test]
fn should_read_the_fixture_line_reply() {
    let line = decode::<String>(&read_fixture(&["line"]));

    assert_eq!(line, Ok("hunter2".to_owned()));
}

#[test]
fn should_read_the_fixture_key_replies() {
    let cases = keys();
    let decoded_keys: Vec<_> = cases
        .iter()
        .map(|(case, _)| decode::<Key>(&read_fixture(&["keys", case])))
        .collect();

    for ((case, key), decoded_key) in cases.into_iter().zip(decoded_keys) {
        assert_eq!(decoded_key, Ok(key), "{case}");
    }
}

#[test]
fn should_lay_out_keys_as_the_fixture_replies() {
    let cases = keys();
    let encoded_keys: Vec<_> = cases.iter().map(|(_, key)| encode_bytes(key)).collect();

    for ((case, _), encoded_key) in cases.into_iter().zip(encoded_keys) {
        assert_eq!(encoded_key, read_fixture(&["keys", case]), "{case}");
    }
}

fn create_gui_ops() -> ApplyGuiOps<'static> {
    ApplyGuiOps {
        ops: Cow::Owned(vec![
            GuiOp::CreateWindow {
                window: 1,
                title: "Login".to_owned(),
                program: "/home/test/login".to_owned(),
                width: 400,
                height: 300,
            },
            GuiOp::AddWidget {
                window: 1,
                id: "user".to_owned(),
                widget: GuiWidget::Input,
                parent: Some("row".to_owned()),
                text: Some("name".to_owned()),
                value: None,
                items: Some(vec!["a".to_owned(), "b".to_owned()]),
                rows: Some(3),
                enabled: Some(false),
                visible: None,
                color: Some("#ff0000".to_owned()),
            },
            GuiOp::SetWidget {
                window: 1,
                id: "user".to_owned(),
                text: None,
                value: Some("bob".to_owned()),
                items: None,
                enabled: Some(true),
                visible: Some(false),
                color: None,
            },
            GuiOp::ShowWindow { window: 1 },
            GuiOp::RemoveWidget {
                window: 1,
                id: "user".to_owned(),
            },
            GuiOp::CloseWindow { window: 1 },
        ]),
        censor: Some(Cow::Owned(vec![CensorMode::Ip, CensorMode::Bank])),
    }
}

fn create_gui_event() -> GuiEvent<'static> {
    GuiEvent {
        window: 1,
        id: Some(Cow::Borrowed("user")),
        kind: GuiEventKind::Submit,
        values: BTreeMap::from([
            ("cb".to_owned(), "1".to_owned()),
            ("user".to_owned(), "bob".to_owned()),
        ]),
    }
}

#[test]
fn should_lay_out_the_window_messages_as_the_fixture() {
    assert_eq!(
        [
            encode_bytes(&create_gui_ops()),
            encode_bytes(&create_gui_event())
        ],
        [read_fixture(&["applyGuiOps"]), read_fixture(&["guiEvent"])]
    );
}

#[test]
fn should_read_the_window_messages_of_the_fixture() {
    assert_eq!(
        decode::<ApplyGuiOps<'static>>(&read_fixture(&["applyGuiOps"])),
        Ok(create_gui_ops())
    );
    assert_eq!(
        decode::<GuiEvent<'static>>(&read_fixture(&["guiEvent"])),
        Ok(create_gui_event())
    );
}

fn create_entries() -> Vec<Output> {
    vec![
        print("10%", true, false),
        Output::Print {
            text: "20%".to_owned(),
            options: PrintOptions {
                new_line: true,
                replace: true,
            },
            original: Some("orig".to_owned()),
        },
        Output::Clear,
        print("", false, false),
    ]
}

fn create_update() -> TerminalUpdate {
    TerminalUpdate {
        prints: Some(3),
        replacement: Some(true),
        work_microseconds: Some(500),
        game_frame: Some(GameFrame {
            time_microseconds: 1_234_567,
            layout_microseconds: Some(12),
            character_count: Some(300),
            extension_microseconds: None,
            command_character_count: Some(7),
            show_count: None,
            png: Some(vec![1, 2, 3].into()),
            capture_microseconds: Some(99),
        }),
    }
}

fn create_key_poll_result() -> KeyPollResult {
    let presses = vec![
        Key::Char('é'),
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::Backspace,
        Key::Delete,
        Key::Insert,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::F(12),
        Key::Shift(Side::Left),
        Key::Control(Side::Right),
        Key::Alt(Side::Left),
    ];

    KeyPollResult {
        key: Some(Key::Up),
        presses: Some(presses),
        active_keys: Some(vec![Key::Shift(Side::Left)]),
    }
}

/// The fixture records the 1.1 encoding of each message; `outputUpdate` and `showScreen` record the 2.0 encoding,
/// which writes `Output.Print.original` and `OutputBatch.update` in the first field block.
#[test]
fn should_lay_out_the_terminal_messages_as_the_fixture() {
    let entries = create_entries();
    let encoded_messages = [
        encode_bytes(&OutputBatch {
            entries: Cow::Borrowed(&entries),
            update: Some(create_update()),
        }),
        encode_bytes(&ShowScreen {
            entries: Cow::Borrowed(&entries),
        }),
        encode_bytes(&PollKey {
            has_key_capture: true,
        }),
        encode_bytes(&OutputLimit {
            excess_units: 1 << 40,
        }),
        encode_bytes(&ProgramStart {}),
        encode_bytes(&TransactionEnd {
            transaction: 7,
            status: Cow::Borrowed("Success"),
            arrival_count: 2,
            failures: Cow::Borrowed(&[1, 4]),
        }),
        encode_bytes(&ReadGuiEvents { count: 300 }),
        encode_bytes(&GuiEventReport {
            window: 2,
            id: Some(Cow::Borrowed("ok")),
            kind: GuiEventKind::Change,
            values: Some(Cow::Borrowed("{\"a\": 1}")),
            drop: Some(GuiEventDrop::WrongWidget),
        }),
        encode_bytes(&create_key_poll_result()),
    ];

    assert_eq!(
        encoded_messages,
        [
            "outputUpdate",
            "showScreen",
            "pollKey",
            "outputLimit",
            "programStart",
            "transactionEnd",
            "readGuiEvents",
            "guiEventReport",
            "keyPollResult",
        ]
        .map(|name| read_fixture(&[name]))
    );
}
