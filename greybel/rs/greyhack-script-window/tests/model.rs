use greyhack_script_window::{
    Appearance, ApplyError, Censor, CloseCause, DisplayItem, GuiEventType, GuiOp, GuiWidgetType,
    WindowAction, WindowHost,
};

use crate::support::{WINDOW, add, add_in, create, login_form, open, set, show};

#[test]
fn should_replace_the_window_on_create() {
    let mut host = open(&login_form());

    host.apply(&[GuiOp::create_window(2, "Next", "other", 300, 200)], 500)
        .expect("the create applies");

    let window = host.window().expect("the new window");

    assert_eq!(
        (window.id(), window.title(), window.is_visible()),
        (2, "Next", false)
    );
    assert_eq!(
        host.former_windows()[0].closure(),
        Some((500, CloseCause::Replacement))
    );
}

#[test]
fn should_ignore_ops_of_another_window() {
    let mut host = open(&login_form());

    host.apply(
        &[
            GuiOp::add_widget(WINDOW + 1, "other", GuiWidgetType::Label, None),
            GuiOp::close_window(WINDOW + 1),
        ],
        0,
    )
    .expect("foreign ops are ignored");

    let window = host.window().expect("the window stays");

    assert!(window.widget("other").is_none());
}

#[test]
fn should_close_on_close_window() {
    let mut host = open(&login_form());

    host.apply(&[GuiOp::close_window(WINDOW), show()], 900)
        .expect("the close applies");

    assert!(host.window().is_none());
    assert_eq!(
        host.former_windows()[0].closure(),
        Some((900, CloseCause::Program))
    );
}

#[test]
fn should_stop_the_ops_at_an_op_the_client_throws_on() {
    let mut host = open(&[create(400, 300)]);

    let error = host
        .apply(
            &[
                set("missing").with_text("x"),
                add("after", GuiWidgetType::Label),
            ],
            0,
        )
        .expect_err("widgets[id] throws");

    assert_eq!(error, ApplyError::UnknownWidget("missing".to_owned()));
    assert!(host.window().expect("the window").widget("after").is_none());
}

#[test]
fn should_keep_an_unnamed_widget_of_a_repeated_id() {
    let mut host = open(&[
        create(400, 300),
        add("a", GuiWidgetType::Label).with_text("first"),
    ]);

    let error = host
        .apply(&[add("a", GuiWidgetType::Button).with_text("second")], 0)
        .expect_err("widgets.Add throws");

    let window = host.window().expect("the window");

    assert_eq!(error, ApplyError::DuplicateWidget("a".to_owned()));
    assert_eq!(window.snapshot().dictionary, ["a"]);
    assert_eq!(
        window.widget("a").map(|widget| widget.text()),
        Some("first")
    );
    assert_eq!(
        window
            .snapshot()
            .widgets
            .iter()
            .map(|widget| (widget.kind, widget.text.clone()))
            .collect::<Vec<_>>(),
        [
            ("label", Some("first".to_owned())),
            ("button", Some(String::new()))
        ]
    );
}

#[test]
fn should_keep_a_list_selection_through_set_items() {
    let mut host = open(&[
        create(400, 300),
        add("list", GuiWidgetType::List)
            .with_items(&["a", "b", "c"])
            .with_value("1"),
        add("drop", GuiWidgetType::Dropdown)
            .with_items(&["a", "b"])
            .with_value("1"),
    ]);
    let value = |host: &WindowHost, id: &str| {
        host.window()
            .and_then(|window| window.widget(id))
            .and_then(|widget| widget.value())
    };

    host.apply(
        &[
            set("list").with_items(&["w", "x", "y", "z"]),
            set("drop").with_items(&["c", "d", "e"]),
        ],
        0,
    )
    .expect("the items apply");

    assert_eq!(
        (value(&host, "list"), value(&host, "drop")),
        (Some("1".to_owned()), Some("0".to_owned()))
    );

    host.apply(&[set("list").with_items(&["only"])], 0)
        .expect("the items apply");

    assert_eq!(value(&host, "list"), Some("-1".to_owned()));
}

#[test]
fn should_parse_numeric_values() {
    let mut host = open(&[
        create(400, 300),
        add("drop", GuiWidgetType::Dropdown).with_items(&["a", "b", "c"]),
        add("bar", GuiWidgetType::Progress),
    ]);

    host.apply(
        &[set("drop").with_value(" 2 "), set("bar").with_value("0.25")],
        0,
    )
    .expect("the values parse");

    let window = host.window().expect("the window");

    assert_eq!(window.widget("drop").map(|widget| widget.option()), Some(2));
    assert_eq!(
        window.widget("bar").map(|widget| widget.progress()),
        Some(0.25)
    );

    let error = host
        .apply(&[set("drop").with_value("1.5")], 0)
        .expect_err("int.Parse throws");

    assert!(matches!(error, ApplyError::Widget { .. }), "{error}");
}

#[test]
fn should_send_values_in_dictionary_order_after_a_removal() {
    let mut host = open(&[
        create(400, 300),
        add("a", GuiWidgetType::Input),
        add("r", GuiWidgetType::Row),
        add_in("x", GuiWidgetType::Input, "r"),
        add_in("y", GuiWidgetType::Input, "r"),
        add("c", GuiWidgetType::Input),
        add("go", GuiWidgetType::Button),
        show(),
    ]);

    host.apply(
        &[
            GuiOp::remove_widget(WINDOW, "r"),
            add("d", GuiWidgetType::Input),
            add("e", GuiWidgetType::Input),
        ],
        0,
    )
    .expect("the ops apply");
    host.update(0);
    host.perform(&WindowAction::Click {
        id: "go".to_owned(),
    })
    .expect("the click");

    let events = host.update(0);
    let keys: Vec<&str> = events[0]
        .values
        .iter()
        .map(|(key, _)| key.as_str())
        .collect();

    assert_eq!(keys, ["a", "e", "d", "c"]);
}

#[test]
fn should_apply_colors_per_widget_kind() {
    let host = open(&[
        create(400, 300),
        add("box", GuiWidgetType::Row).with_color("#204060"),
        add_in("inner", GuiWidgetType::Button, "box").with_color("#FF0000"),
        add("bar", GuiWidgetType::Progress).with_color("#00FF00"),
    ]);
    let snapshot = host.window().expect("the window").snapshot();
    let find = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|widget| widget.id == id)
            .expect("the widget")
    };
    let (row, inner) = (
        find("box").rect.expect("laid out"),
        find("inner").rect.expect("laid out"),
    );

    assert_eq!(
        (
            find("box").color.as_deref(),
            find("inner").color.as_deref(),
            find("bar").color.as_deref()
        ),
        (Some("#204060"), Some("#FF0000"), Some("#00FF00"))
    );
    assert_eq!((inner.x - row.x, inner.y - row.y), (8.0, 6.0));
    assert_eq!(row.right() - inner.right(), 8.0);
}

#[test]
fn should_censor_texts_and_items_but_not_values() {
    let mut host = WindowHost::new(
        Appearance::game(),
        Censor {
            ip: true,
            ..Censor::default()
        },
    );

    host.apply(
        &[
            create(400, 300),
            add("text", GuiWidgetType::Label).with_text("at 1.2.3.4"),
            add("list", GuiWidgetType::List).with_items(&["8.8.8.8"]),
            add("field", GuiWidgetType::Input).with_value("1.2.3.4"),
            add("go", GuiWidgetType::Button),
            show(),
        ],
        0,
    )
    .expect("the ops apply");
    host.update(0);

    let window = host.window().expect("the window");

    assert_eq!(
        (
            window.widget("text").map(|widget| widget.text()),
            window
                .widget("list")
                .map(|widget| widget.items()[0].as_str()),
            window.widget("field").map(|widget| widget.input()),
        ),
        (
            Some("at 1<mark=#534D4aFf>.2.3.</mark>4"),
            Some("8<mark=#534D4aFf>.8.8.</mark>8"),
            Some("1.2.3.4")
        )
    );

    host.perform(&WindowAction::Click {
        id: "go".to_owned(),
    })
    .expect("the click");

    let events = host.update(0);

    assert_eq!(events[0].kind, GuiEventType::Click);
    assert_eq!(events[0].find_value("field"), Some("1.2.3.4"));
}

#[test]
fn should_fade_a_disabled_text_widget() {
    let host = open(&[
        create(400, 300),
        add("stop", GuiWidgetType::Button)
            .with_text("Stop")
            .with_interactable(false),
        add("name", GuiWidgetType::Input)
            .with_value("bob")
            .with_interactable(false),
        show(),
    ]);
    let list = host.window().expect("the window").display_list();
    let alpha = |target: &str| {
        list.items.iter().find_map(|item| match item {
            DisplayItem::Text { text, style, .. } if text == target => Some(style.color.a),
            _ => None,
        })
    };

    assert_eq!((alpha("Stop"), alpha("bob")), (Some(128), Some(255)));
}

#[test]
fn should_size_rows_of_lists_and_text_areas() {
    let host = open(&[
        create(400, 400),
        add("list", GuiWidgetType::List)
            .with_items(&["a"])
            .with_rows(3),
        add("area", GuiWidgetType::TextArea).with_rows(3),
    ]);
    let window = host.window().expect("the window");
    let snapshot = window.snapshot();
    let height = |id: &str| {
        snapshot
            .widgets
            .iter()
            .find(|widget| widget.id == id)
            .and_then(|widget| widget.rect)
            .map(|rect| rect.height)
    };

    // The list prefab's item is 22 high; the text area's 30 grows by Rubik's 18.96 line a row past the first.
    assert_eq!(height("list"), Some(66.0));
    assert!(height("area").is_some_and(|height| (height - (30.0 + 2.0 * 18.96)).abs() < 0.01));
}
