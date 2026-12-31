use std::collections::BTreeMap;

use greybel_interpreter::Value;
use greybel_io::{GuiEvent, GuiEventDrop, GuiEventKind, GuiOp, GuiWidget};

use super::{GuiState, ScriptValue, WidgetSpec};
use crate::game::client::gui::GuiError;

struct Fixture {
    state: GuiState,
    window: u64,
}

impl Fixture {
    fn new() -> Self {
        let mut state = GuiState::default();
        let window = state
            .create_window("Title".to_owned(), (400, 300), "app".to_owned(), 0)
            .expect("no window is open");

        Self { state, window }
    }

    fn spec(kind: GuiWidget, id: &str) -> WidgetSpec {
        WidgetSpec {
            kind,
            id: id.to_owned(),
            text: None,
            value: None,
            items: None,
            visible_rows: 0,
        }
    }

    fn add(&mut self, kind: GuiWidget, id: &str) -> Result<u64, GuiError> {
        self.add_spec(Self::spec(kind, id))
    }

    fn add_spec(&mut self, spec: WidgetSpec) -> Result<u64, GuiError> {
        self.add_to(self.window, spec)
    }

    fn add_to(&mut self, parent: u64, spec: WidgetSpec) -> Result<u64, GuiError> {
        self.state
            .add_widget(parent, spec, "add")
            .map(|serial| serial.expect("the parent accepts widgets"))
    }

    fn items(count: usize, length: usize) -> Vec<String> {
        (0..count).map(|_| "x".repeat(length)).collect()
    }

    fn take(&mut self) -> Vec<GuiOp> {
        self.state.take_ops().unwrap_or_default()
    }

    fn event(kind: GuiEventKind, id: Option<&str>, values: &[(&str, &str)]) -> GuiEvent {
        GuiEvent {
            window: 1,
            id: id.map(str::to_owned),
            kind,
            values: values
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    fn show(&mut self) {
        assert!(self.state.show_window(self.window));
    }

    fn deliver(&mut self, event: GuiEvent) -> Option<super::EventResult> {
        let _ = self.state.add_event(event);

        self.state.take_event(self.window)
    }
}

#[test]
fn should_refuse_a_second_window_while_one_is_open_shown_or_not() {
    let mut fixture = Fixture::new();

    let second = fixture
        .state
        .create_window("Other".to_owned(), (400, 300), "app".to_owned(), 0);

    assert_eq!(second, Err(GuiError::WindowOpen));
    assert_eq!(
        GuiError::WindowOpen.to_string(),
        "create_window: a window is already open"
    );
}

#[test]
fn should_clamp_the_window_size_and_number_windows_from_one() {
    let mut state = GuiState::default();

    let _ = state.create_window("T".to_owned(), (10, 5000), "app".to_owned(), 0);

    assert_eq!(
        state.take_ops(),
        Some(vec![GuiOp::CreateWindow {
            window: 1,
            title: "T".to_owned(),
            program: "app".to_owned(),
            width: 200,
            height: 1000,
        }])
    );
}

#[test]
fn should_refuse_an_id_in_use_with_the_id_in_the_message() {
    let mut fixture = Fixture::new();

    let _ = fixture.add(GuiWidget::Label, "a");

    let error = fixture
        .add(GuiWidget::Button, "a")
        .expect_err("the id is in use");

    assert_eq!(error.to_string(), "add: id already in use: a");
}

#[test]
fn should_refuse_the_65th_widget() {
    let mut fixture = Fixture::new();

    for index in 0..GuiState::MAX_WIDGETS {
        fixture
            .add(GuiWidget::Label, &index.to_string())
            .expect("within the limit");
    }

    let error = fixture
        .add(GuiWidget::Label, "last")
        .expect_err("over the limit");

    assert_eq!(error.to_string(), "add: too many widgets in the window");
}

#[test]
fn should_refuse_the_33rd_input() {
    let mut fixture = Fixture::new();

    for index in 0..GuiState::MAX_INPUTS {
        fixture
            .add(GuiWidget::Checkbox, &index.to_string())
            .expect("within the limit");
    }

    let error = fixture
        .add(GuiWidget::Dropdown, "last")
        .expect_err("over the limit");
    let label = fixture.add(GuiWidget::Label, "label");

    assert_eq!(error.to_string(), "add: too many inputs in the window");
    assert!(label.is_ok());
}

#[test]
fn should_reserve_input_text_capacity_for_every_type() {
    let mut fixture = Fixture::new();

    for index in 0..4 {
        fixture
            .add(GuiWidget::TextArea, &index.to_string())
            .expect("8000 of 8192");
    }

    let input = fixture
        .add(GuiWidget::Password, "input")
        .expect_err("8256 > 8192");

    assert_eq!(input.to_string(), "add: too much input text in the window");

    for index in 0..30 {
        fixture
            .add(GuiWidget::Label, &format!("l{index}"))
            .expect("a label reserves no capacity");
    }
}

#[test]
fn should_refuse_an_invalid_initial_value() {
    let mut fixture = Fixture::new();
    let spec = WidgetSpec {
        value: Some("2".to_owned()),
        items: Some(vec!["a".to_owned()]),
        ..Fixture::spec(GuiWidget::Dropdown, "d")
    };

    let error = fixture.add_spec(spec).expect_err("index 2 of one item");

    assert_eq!(error.to_string(), "add: invalid value");
}

#[test]
fn should_count_window_text_in_utf16_units() {
    let mut fixture = Fixture::new();

    for index in 0..2 {
        let spec = WidgetSpec {
            text: Some("😀".repeat(2000)),
            ..Fixture::spec(GuiWidget::Label, &index.to_string())
        };

        fixture.add_spec(spec).expect("4000 units");
    }

    let spec = WidgetSpec {
        text: Some("😀".repeat(2000)),
        ..Fixture::spec(GuiWidget::Label, "third")
    };
    let third = fixture.add_spec(spec);
    let spec = WidgetSpec {
        text: Some("x".repeat(4001)),
        ..Fixture::spec(GuiWidget::Label, "fourth")
    };
    let fourth = fixture.add_spec(spec).expect_err("16001 units");

    assert!(third.is_ok());
    assert_eq!(fourth.to_string(), "add: too much text in the window");
}

#[test]
fn should_count_list_rows_by_items_and_keep_them_when_the_text_fails() {
    let mut fixture = Fixture::new();

    for index in 0..3 {
        let spec = WidgetSpec {
            items: Some(Fixture::items(100, 1)),
            ..Fixture::spec(GuiWidget::List, &index.to_string())
        };

        fixture.add_spec(spec).expect("300 rows");
    }

    let filler = WidgetSpec {
        text: Some("x".repeat(4000)),
        ..Fixture::spec(GuiWidget::Label, "filler")
    };

    fixture.add_spec(filler).expect("4300 units");

    let filler = WidgetSpec {
        text: Some("x".repeat(4000)),
        ..Fixture::spec(GuiWidget::Label, "filler2")
    };

    fixture.add_spec(filler).expect("8300 units");

    let text_failure = WidgetSpec {
        items: Some(Fixture::items(60, 64)),
        ..Fixture::spec(GuiWidget::List, "text_failure")
    };
    let leak = fixture.add_spec(text_failure).expect_err("3840 more units");
    let after = WidgetSpec {
        items: Some(Fixture::items(41, 1)),
        ..Fixture::spec(GuiWidget::List, "after")
    };
    let rows_after_failure = fixture.add_spec(after).expect_err("360 + 41 rows");

    assert_eq!(leak.to_string(), "add: too much text in the window");
    assert_eq!(
        rows_after_failure.to_string(),
        "add: too many rows in the window"
    );
}

#[test]
fn should_keep_the_rows_of_set_items_when_its_text_fails() {
    let mut fixture = Fixture::new();
    let list = fixture
        .add_spec(WidgetSpec {
            items: Some(Vec::new()),
            ..Fixture::spec(GuiWidget::List, "list")
        })
        .expect("an empty list");

    for index in 0..3 {
        fixture
            .add_spec(WidgetSpec {
                text: Some("x".repeat(4000)),
                ..Fixture::spec(GuiWidget::Label, &index.to_string())
            })
            .expect("12000 units");
    }

    let error = fixture
        .state
        .set_items(list, Fixture::items(100, 1))
        .expect_err("100 more units");
    let other = fixture
        .add_spec(WidgetSpec {
            items: Some(Fixture::items(301, 0)),
            ..Fixture::spec(GuiWidget::List, "other")
        })
        .expect_err("100 + 301 rows");

    assert_eq!(error.to_string(), "set_items: too much text in the window");
    assert_eq!(other.to_string(), "add: too many rows in the window");
}

#[test]
fn should_merge_setters_into_the_unsent_add() {
    let mut fixture = Fixture::new();
    let button = fixture.add(GuiWidget::Button, "b").expect("a button");

    let _ = fixture.take();
    let progress = fixture
        .add(GuiWidget::Progress, "p")
        .expect("a progress bar");

    fixture.state.enable(button, false).expect("a button");
    fixture
        .state
        .set_text(button, "Go".to_owned())
        .expect("a button");
    assert!(fixture.state.set_visible(progress, false));
    fixture
        .state
        .set_color(progress, "#00ff00".to_owned())
        .expect("a progress bar");
    fixture
        .state
        .set_value(progress, &Value::from(0.5))
        .expect("a progress bar");

    assert_eq!(
        fixture.take(),
        [
            GuiOp::AddWidget {
                window: 1,
                id: "p".to_owned(),
                widget: GuiWidget::Progress,
                parent: None,
                text: None,
                value: Some("0.5".to_owned()),
                items: None,
                rows: None,
                enabled: None,
                visible: Some(false),
                color: Some("#00ff00".to_owned()),
            },
            GuiOp::SetWidget {
                window: 1,
                id: "b".to_owned(),
                text: Some("Go".to_owned()),
                value: None,
                items: None,
                enabled: Some(false),
                visible: None,
                color: None,
            },
        ]
    );
}

#[test]
fn should_clamp_visible_rows_and_send_them_only_with_the_add() {
    let mut fixture = Fixture::new();
    let spec = WidgetSpec {
        value: Some(String::new()),
        visible_rows: 50,
        ..Fixture::spec(GuiWidget::TextArea, "t")
    };

    fixture.add_spec(spec).expect("a text area");

    let ops = fixture.take();

    assert!(matches!(&ops[1], GuiOp::AddWidget { rows: Some(20), .. }));
}

#[test]
fn should_drop_the_ops_of_a_widget_removed_before_its_add_left() {
    let mut fixture = Fixture::new();

    let _ = fixture.take();
    let row = fixture.add(GuiWidget::Row, "row").expect("a row");
    let child = WidgetSpec {
        text: Some("x".repeat(4000)),
        ..Fixture::spec(GuiWidget::Label, "child")
    };

    fixture.add_to(row, child).expect("a label in the row");

    assert!(fixture.state.remove_widget(row));
    assert_eq!(fixture.take(), []);

    for index in 0..3 {
        let spec = WidgetSpec {
            text: Some("x".repeat(4000)),
            ..Fixture::spec(GuiWidget::Label, &index.to_string())
        };

        fixture
            .add_spec(spec)
            .expect("the removed text is refunded");
    }
}

#[test]
fn should_send_remove_for_a_widget_the_client_knows() {
    let mut fixture = Fixture::new();
    let label = fixture.add(GuiWidget::Label, "l").expect("a label");

    let _ = fixture.take();
    let _ = fixture.state.set_text(label, "new".to_owned());

    assert!(fixture.state.remove_widget(label));
    assert_eq!(
        fixture.take(),
        [GuiOp::RemoveWidget {
            window: 1,
            id: "l".to_owned(),
        }]
    );
}

#[test]
fn should_forget_a_removed_widget_object_after_its_id_is_reused() {
    let mut fixture = Fixture::new();
    let old = fixture.add(GuiWidget::Label, "l").expect("a label");

    assert!(fixture.state.remove_widget(old));

    let new = fixture.add(GuiWidget::Label, "l").expect("the id is free");

    assert_eq!(fixture.state.set_text(old, "x".to_owned()), Ok(false));
    assert_eq!(fixture.state.set_text(new, "x".to_owned()), Ok(true));
    assert!(!fixture.state.remove_widget(old));
}

#[test]
fn should_list_values_in_dictionary_order_after_a_removal() {
    let mut fixture = Fixture::new();
    let first = fixture.add(GuiWidget::Checkbox, "a").expect("a checkbox");

    fixture.add(GuiWidget::Checkbox, "b").expect("a checkbox");
    fixture.show();
    fixture.state.remove_widget(first);
    fixture.add(GuiWidget::Checkbox, "c").expect("a checkbox");

    let event = Fixture::event(GuiEventKind::Close, None, &[]);
    let result = fixture.deliver(event).expect("close is accepted");
    let ids: Vec<&str> = result.values.iter().map(|(id, _)| id.as_str()).collect();

    assert_eq!(ids, ["c", "b"]);
}

#[test]
fn should_never_send_a_window_created_and_closed_in_one_flush() {
    let mut fixture = Fixture::new();

    fixture.add(GuiWidget::Label, "l").expect("a label");

    assert!(fixture.state.close_window(fixture.window));
    assert_eq!(fixture.state.take_ops(), None);
}

#[test]
fn should_close_a_sent_window_and_drop_its_op_queue() {
    let mut fixture = Fixture::new();

    let _ = fixture.take();

    fixture.add(GuiWidget::Label, "l").expect("a label");

    assert!(fixture.state.close_window(fixture.window));
    assert!(!fixture.state.close_window(fixture.window));
    assert_eq!(fixture.take(), [GuiOp::CloseWindow { window: 1 }]);
}

#[test]
fn should_close_only_windows_deeper_than_the_depth() {
    let mut state = GuiState::default();
    let window = state
        .create_window("T".to_owned(), (400, 300), "app".to_owned(), 1)
        .expect("no window is open");

    state.close_window_above(Some(1));

    let is_open_at_own_depth = state.has_window(window);

    state.close_window_above(Some(0));

    assert!(is_open_at_own_depth);
    assert!(!state.has_window(window));
}

#[test]
fn should_queue_show_once() {
    let mut fixture = Fixture::new();

    fixture.show();
    fixture.show();

    assert_eq!(fixture.take()[1..], [GuiOp::ShowWindow { window: 1 }]);
}

#[test]
fn should_drop_events_the_game_drops() {
    let mut fixture = Fixture::new();
    let button = fixture.add(GuiWidget::Button, "b").expect("a button");
    let row = fixture.add(GuiWidget::Row, "row").expect("a row");

    fixture
        .add_to(row, Fixture::spec(GuiWidget::Button, "inner"))
        .expect("a button");
    fixture.add(GuiWidget::Label, "label").expect("a label");

    let invisible_window = fixture.deliver(Fixture::event(GuiEventKind::Click, Some("b"), &[]));

    fixture.show();
    fixture.state.enable(button, false).expect("a button");
    fixture.state.set_visible(row, false);

    let inactive_widget = fixture.deliver(Fixture::event(GuiEventKind::Click, Some("b"), &[]));
    let invisible_widget = fixture.deliver(Fixture::event(GuiEventKind::Click, Some("inner"), &[]));
    let wrong_type = fixture.deliver(Fixture::event(GuiEventKind::Click, Some("label"), &[]));
    let missing = fixture.deliver(Fixture::event(GuiEventKind::Change, Some("missing"), &[]));
    let other_window = fixture.deliver(GuiEvent {
        window: 2,
        ..Fixture::event(GuiEventKind::Close, None, &[])
    });

    assert_eq!(
        (
            invisible_window,
            inactive_widget,
            invisible_widget,
            wrong_type,
            missing,
            other_window
        ),
        (None, None, None, None, None, None)
    );
    assert!(fixture.state.has_window(fixture.window));
}

#[test]
fn should_queue_at_most_16_events_on_the_window() {
    let mut fixture = Fixture::new();

    fixture.add(GuiWidget::Button, "b").expect("a button");
    fixture.show();

    let drops: Vec<Option<GuiEventDrop>> = (0..17)
        .map(|_| {
            fixture
                .state
                .add_event(Fixture::event(GuiEventKind::Click, Some("b"), &[]))
                .err()
        })
        .collect();
    let result = std::iter::from_fn(|| fixture.state.take_event(fixture.window)).count();

    assert_eq!(result, GuiState::EVENT_QUEUE_LIMIT);
    assert_eq!(drops[15..], [None, Some(GuiEventDrop::FullQueue)]);
}

#[test]
fn should_name_why_it_drops_an_event() {
    let mut fixture = Fixture::new();
    let button = fixture.add(GuiWidget::Button, "b").expect("a button");
    let row = fixture.add(GuiWidget::Row, "row").expect("a row");

    fixture
        .add_to(row, Fixture::spec(GuiWidget::Button, "inner"))
        .expect("a button");
    fixture.add(GuiWidget::Label, "label").expect("a label");

    let add = |fixture: &mut Fixture, event| fixture.state.add_event(event).err();
    let click = |id| Fixture::event(GuiEventKind::Click, Some(id), &[]);
    let invisible_window = add(&mut fixture, click("b"));

    fixture.show();
    fixture.state.enable(button, false).expect("a button");
    fixture.state.set_visible(row, false);

    let drops = [
        invisible_window,
        add(&mut fixture, click("b")),
        add(&mut fixture, click("inner")),
        add(&mut fixture, click("label")),
        add(&mut fixture, click("missing")),
        add(
            &mut fixture,
            GuiEvent {
                window: 2,
                ..Fixture::event(GuiEventKind::Close, None, &[])
            },
        ),
    ];

    assert_eq!(
        drops,
        [
            Some(GuiEventDrop::InvisibleWindow),
            Some(GuiEventDrop::InactiveWidget),
            Some(GuiEventDrop::InvisibleWidget),
            Some(GuiEventDrop::WrongWidget),
            Some(GuiEventDrop::UnknownWidget),
            Some(GuiEventDrop::OtherWindow),
        ]
    );
}

#[test]
fn should_apply_valid_event_values_and_ignore_invalid_ones() {
    let mut fixture = Fixture::new();
    let input = fixture
        .add_spec(WidgetSpec {
            value: Some(String::new()),
            ..Fixture::spec(GuiWidget::Input, "name")
        })
        .expect("an input");
    let list = fixture
        .add_spec(WidgetSpec {
            items: Some(vec!["a".to_owned(), "b".to_owned()]),
            value: Some("-1".to_owned()),
            ..Fixture::spec(GuiWidget::List, "list")
        })
        .expect("a list");

    fixture.state.enable(input, false).expect("an input");
    fixture.show();

    let event = Fixture::event(
        GuiEventKind::Change,
        Some("list"),
        &[("name", "Ann"), ("list", "5"), ("unknown", "x")],
    );
    let result = fixture.deliver(event).expect("a change of a list");

    assert_eq!(result.id.as_deref(), Some("list"));
    assert_eq!(
        result.values,
        [
            ("name".to_owned(), ScriptValue::Text("Ann".to_owned())),
            ("list".to_owned(), ScriptValue::Number(-1.0)),
        ]
    );
    assert_eq!(
        fixture.state.find_value(list),
        Some(ScriptValue::Number(-1.0))
    );
}

#[test]
fn should_remove_the_window_on_close_without_an_op() {
    let mut fixture = Fixture::new();

    fixture.show();

    let _ = fixture.take();
    let result = fixture
        .deliver(Fixture::event(GuiEventKind::Close, Some("ignored"), &[]))
        .expect("close is accepted");

    assert_eq!((result.kind, result.id), (GuiEventKind::Close, None));
    assert!(!fixture.state.has_window(fixture.window));
    assert_eq!(fixture.state.take_ops(), None);
}

#[test]
fn should_validate_values_as_the_game() {
    let mut fixture = Fixture::new();
    let dropdown = fixture
        .add_spec(WidgetSpec {
            items: Some(Vec::new()),
            value: Some("0".to_owned()),
            ..Fixture::spec(GuiWidget::Dropdown, "d")
        })
        .expect("index 0 of no items");
    let list = fixture
        .add_spec(WidgetSpec {
            items: Some(Fixture::items(3, 1)),
            value: Some("-1".to_owned()),
            ..Fixture::spec(GuiWidget::List, "l")
        })
        .expect("no item");
    let progress = fixture
        .add(GuiWidget::Progress, "p")
        .expect("a progress bar");
    let is_invalid =
        |result: Result<bool, GuiError>| result == Err(GuiError::InvalidValue("set_value"));

    assert!(is_invalid(
        fixture.state.set_value(dropdown, &Value::from(-1.0))
    ));
    assert!(is_invalid(fixture.state.set_value(list, &Value::from(1.5))));
    assert!(is_invalid(fixture.state.set_value(list, &Value::from("1"))));
    assert!(is_invalid(
        fixture.state.set_value(progress, &Value::from(1.5))
    ));
    assert_eq!(fixture.state.set_value(list, &Value::from(2.0)), Ok(true));
    assert_eq!(
        fixture.state.set_value(progress, &Value::from(1e-5)),
        Ok(true)
    );
    assert_eq!(
        fixture.state.find_value(progress),
        Some(ScriptValue::Number(1e-5))
    );
}

#[test]
fn should_format_numbers_round_trip() {
    let mut fixture = Fixture::new();
    let progress = fixture
        .add(GuiWidget::Progress, "p")
        .expect("a progress bar");

    let _ = fixture.take();

    fixture
        .state
        .set_value(progress, &Value::from(0.1 + 0.2))
        .expect("within 0 and 1");

    let ops = fixture.take();

    assert!(matches!(
        &ops[0],
        GuiOp::SetWidget { value: Some(value), .. } if value == "0.30000000000000004"
    ));
}

#[test]
fn should_reject_setters_a_widget_type_lacks() {
    let mut fixture = Fixture::new();
    let label = fixture.add(GuiWidget::Label, "l").expect("a label");
    let input = fixture.add(GuiWidget::Input, "i").expect("an input");
    let button = fixture.add(GuiWidget::Button, "b").expect("a button");

    assert_eq!(
        fixture.state.set_text(input, String::new()),
        Err(GuiError::NoText)
    );
    assert_eq!(
        fixture.state.set_value(label, &Value::from(1.0)),
        Err(GuiError::NoValue)
    );
    assert_eq!(
        fixture.state.set_items(label, Vec::new()),
        Err(GuiError::NoItems)
    );
    assert_eq!(
        fixture.state.enable(label, true),
        Err(GuiError::NotInteractive)
    );
    assert_eq!(
        fixture.state.set_color(label, "#000000".to_owned()),
        Err(GuiError::NoColor)
    );
    assert_eq!(
        fixture.state.set_color(button, "#00000g".to_owned()),
        Err(GuiError::InvalidColor)
    );
    assert_eq!(
        fixture.state.set_color(button, "000000".to_owned()),
        Err(GuiError::InvalidColor)
    );
}

#[test]
fn should_reset_the_value_when_items_change() {
    let mut fixture = Fixture::new();
    let dropdown = fixture
        .add_spec(WidgetSpec {
            items: Some(Fixture::items(3, 1)),
            value: Some("2".to_owned()),
            ..Fixture::spec(GuiWidget::Dropdown, "d")
        })
        .expect("a dropdown");

    fixture
        .state
        .set_items(dropdown, Fixture::items(5, 1))
        .expect("a dropdown");

    assert_eq!(
        fixture.state.find_value(dropdown),
        Some(ScriptValue::Number(0.0))
    );
}

#[test]
fn should_add_to_a_container_but_not_to_a_widget() {
    let mut fixture = Fixture::new();
    let column = fixture.add(GuiWidget::Column, "c").expect("a column");
    let label = fixture.add(GuiWidget::Label, "l").expect("a label");

    let in_column = fixture.state.add_widget(
        column,
        Fixture::spec(GuiWidget::Label, "inner"),
        "add_label",
    );
    let in_label = fixture.state.add_widget(
        label,
        Fixture::spec(GuiWidget::Label, "inner2"),
        "add_label",
    );

    assert!(matches!(in_column, Ok(Some(_))));
    assert_eq!(in_label, Ok(None));
}
