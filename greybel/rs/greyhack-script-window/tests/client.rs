use greyhack_script_window::{
    GuiEvent, GuiEventType, GuiWidgetType, PageOutcome, Refusal, WindowAction, WindowHost,
};

use crate::support::client::{click, outcomes, two_buttons};
use crate::support::{add, add_in, create, login_form, open, set, show};

#[test]
fn should_send_a_click_with_every_value() {
    let mut host = open(&login_form());

    click(&mut host, "ok");

    let values = [
        ("user", "bob"),
        ("pass", "secret"),
        ("remember", "1"),
        ("mode", "0"),
    ];

    assert_eq!(
        host.update(0),
        [GuiEvent {
            window: 1,
            id: Some("ok".to_owned()),
            kind: GuiEventType::Click,
            values: values
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }]
    );
}

#[test]
fn should_space_events_by_200_ms() {
    let mut host = two_buttons();

    click(&mut host, "a");
    click(&mut host, "b");

    let event_counts: Vec<usize> = [0, 100, 199, 200, 300]
        .into_iter()
        .map(|time| host.update(time).len())
        .collect();

    assert_eq!(event_counts, [1, 0, 0, 1, 0]);
    assert_eq!(host.next_event_time(), None);
}

#[test]
fn should_drop_an_event_equal_to_the_last_queued_one() {
    let mut host = two_buttons();

    click(&mut host, "a");
    click(&mut host, "a");
    click(&mut host, "b");
    click(&mut host, "a");

    assert_eq!(
        outcomes(&host),
        [
            PageOutcome::Queue,
            PageOutcome::Duplicate,
            PageOutcome::Queue,
            PageOutcome::Queue
        ]
    );
}

#[test]
fn should_queue_the_same_event_again_once_the_queue_is_empty() {
    let mut host = two_buttons();

    click(&mut host, "a");
    host.update(0);
    click(&mut host, "a");

    assert_eq!(
        outcomes(&host),
        [PageOutcome::Send { time: 0 }, PageOutcome::Queue]
    );
}

#[test]
fn should_drop_events_beyond_16_queued() {
    let mut host = two_buttons();

    for index in 0..17 {
        click(&mut host, if index % 2 == 0 { "a" } else { "b" });
    }

    let log = outcomes(&host);

    assert_eq!(log[..16], [PageOutcome::Queue; 16]);
    assert_eq!(log[16], PageOutcome::Full);
}

#[test]
fn should_clear_the_queue_and_close_at_once() {
    let mut host = two_buttons();

    click(&mut host, "a");
    host.update(0);
    click(&mut host, "b");
    click(&mut host, "a");
    host.update(50);
    host.perform(&WindowAction::Close).expect("the close");

    let events = host.update(60);

    assert_eq!(
        events
            .iter()
            .map(|event| (event.id.clone(), event.kind))
            .collect::<Vec<_>>(),
        [(None, GuiEventType::Close)]
    );
    assert!(host.window().is_none());
    assert_eq!(
        outcomes(&host),
        [
            PageOutcome::Send { time: 0 },
            PageOutcome::Clear,
            PageOutcome::Clear,
            PageOutcome::Send { time: 50 }
        ]
    );
}

#[test]
fn should_collect_the_values_each_widget_reports() {
    let mut host = open(&[
        create(400, 400),
        add("label", GuiWidgetType::Label).with_text("x"),
        add("field", GuiWidgetType::Input).with_value("1.2.3.4"),
        add("secret", GuiWidgetType::Password).with_value("pw"),
        add("area", GuiWidgetType::TextArea).with_value("a\nb"),
        add("check", GuiWidgetType::Checkbox),
        add("drop", GuiWidgetType::Dropdown)
            .with_items(&["a", "b"])
            .with_value("1"),
        add("list", GuiWidgetType::List).with_items(&["a"]),
        add("bar", GuiWidgetType::Progress).with_value("0.5"),
        add("box", GuiWidgetType::Column),
        add_in("go", GuiWidgetType::Button, "box"),
        show(),
    ]);

    click(&mut host, "go");

    let events = host.update(0);

    assert_eq!(
        events[0].values,
        [
            ("field", "1.2.3.4"),
            ("secret", "pw"),
            ("area", "a\nb"),
            ("check", "0"),
            ("drop", "1"),
            ("list", "-1")
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
    );
}

#[test]
fn should_refuse_what_a_player_cannot_do() {
    let mut host = open(&[
        create(400, 300),
        add("off", GuiWidgetType::Button).with_interactable(false),
        add("box", GuiWidgetType::Row).with_visible(false),
        add_in("inside", GuiWidgetType::Button, "box"),
        add("text", GuiWidgetType::Label),
        show(),
    ]);
    let action = |id: &str| WindowAction::Click { id: id.to_owned() };

    assert_eq!(
        host.perform(&action("off")),
        Err(Refusal::Inactive("off".to_owned()))
    );
    assert_eq!(
        host.perform(&action("inside")),
        Err(Refusal::Invisible("inside".to_owned()))
    );
    assert_eq!(
        host.perform(&action("none")),
        Err(Refusal::UnknownWidget("none".to_owned()))
    );
    assert_eq!(
        host.perform(&action("text")),
        Err(Refusal::WrongKind {
            id: "text".to_owned(),
            kind: "label",
            action: "be clicked"
        })
    );

    let mut invisible_host = open(&[create(400, 300), add("a", GuiWidgetType::Button)]);

    assert_eq!(
        invisible_host.perform(&action("a")),
        Err(Refusal::WindowInvisible)
    );
}

#[test]
fn should_send_one_change_for_a_list_selection() {
    let mut host = open(&[
        create(400, 300),
        add("list", GuiWidgetType::List)
            .with_items(&["a", "b", "c"])
            .with_value("0"),
        show(),
    ]);

    host.perform(&WindowAction::Change {
        id: "list".to_owned(),
        value: Some("2".to_owned()),
    })
    .expect("the change");

    let events = host.update(0);

    assert_eq!(
        outcomes(&host)[..2],
        [PageOutcome::Send { time: 0 }, PageOutcome::Duplicate]
    );
    assert_eq!(events[0].find_value("list"), Some("2"));
}

#[test]
fn should_choose_a_dropdown_option_with_the_pointer() {
    let mut host = open(&[
        create(400, 300),
        add("drop", GuiWidgetType::Dropdown).with_items(&["a", "b"]),
        show(),
    ]);
    let rect = |host: &WindowHost, id: &str| {
        host.window()
            .expect("the window")
            .snapshot()
            .widgets
            .into_iter()
            .find(|widget| widget.id == id)
            .and_then(|widget| widget.rect)
            .expect("laid out")
    };
    let dropdown = rect(&host, "drop");
    let centre = [dropdown.x + 10.0, dropdown.y + dropdown.height / 2.0];

    host.pointer_down(centre);
    host.pointer_up(centre);

    assert_eq!(
        host.window().and_then(|window| window.open_dropdown()),
        Some("drop")
    );

    let item_region = host
        .window()
        .expect("the window")
        .display_list()
        .regions
        .into_iter()
        .find(|region| {
            region.part
                == greyhack_script_window::HitPart::PopupItem {
                    id: "drop".to_owned(),
                    index: 1,
                }
        })
        .expect("the second option");
    let option = [item_region.rect.x + 5.0, item_region.rect.y + 5.0];

    host.pointer_down(option);
    host.pointer_up(option);

    let window = host.window().expect("the window");

    assert_eq!(
        (
            window.open_dropdown(),
            window.widget("drop").map(|widget| widget.option()),
            window.selection()
        ),
        (None, Some(1), None)
    );
    assert_eq!(host.update(0)[0].find_value("drop"), Some("1"));
}

#[test]
fn should_not_send_change_for_the_same_option() {
    let mut host = open(&[
        create(400, 300),
        add("drop", GuiWidgetType::Dropdown).with_items(&["a", "b"]),
        add("check", GuiWidgetType::Checkbox).with_value("1"),
        show(),
    ]);

    assert_eq!(
        host.perform(&WindowAction::Change {
            id: "drop".to_owned(),
            value: Some("0".to_owned())
        }),
        Err(Refusal::SameValue("drop".to_owned()))
    );
    assert_eq!(
        host.perform(&WindowAction::Change {
            id: "check".to_owned(),
            value: Some("1".to_owned())
        }),
        Err(Refusal::SameValue("check".to_owned()))
    );
    host.apply(&[set("drop").with_value("1")], 0)
        .expect("a value");
    assert!(host.update(0).is_empty());
}

#[test]
fn should_type_and_submit_an_input() {
    let mut host = open(&login_form());

    host.perform(&WindowAction::Set {
        values: vec![("user".to_owned(), "alice\nx".to_owned())],
    })
    .expect("the typing");
    host.perform(&WindowAction::Submit {
        id: "user".to_owned(),
        value: None,
    })
    .expect("the submit");

    let events = host.update(0);

    assert_eq!(
        (events[0].kind, events[0].find_value("user")),
        (GuiEventType::Submit, Some("alicex"))
    );
}
