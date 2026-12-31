use greybel_test_support::definition::meta::{assert_no_errors, find_consistency_errors};

#[test]
fn should_bundle_consistent_data() {
    let container = greyscript_meta::container();

    let errors = find_consistency_errors(container);

    assert_no_errors(&errors);
}

/// `GreyInterpreter.cs` `GuiContainerMethods`, `WindowType`, `ContainerType` and `WidgetType`: method key and intrinsic.
const GUI_ADD_METHODS: [&str; 10] = [
    "add_label",
    "add_button",
    "add_input",
    "add_textarea",
    "add_checkbox",
    "add_dropdown",
    "add_list",
    "add_progress",
    "add_row",
    "add_column",
];
const GUI_CLASS_METHODS: [(&str, &[(&str, &str)]); 3] = [
    (
        "window",
        &[
            ("show", "show_window"),
            ("close", "close_window"),
            ("wait_event", "wait_event"),
            ("poll_event", "poll_event"),
        ],
    ),
    (
        "container",
        &[
            ("set_color", "set_color"),
            ("set_visible", "set_visible"),
            ("remove", "remove_widget"),
        ],
    ),
    (
        "widget",
        &[
            ("set_text", "set_text"),
            ("set_value", "set_value"),
            ("set_items", "set_items"),
            ("set_enabled", "set_enabled"),
            ("set_visible", "set_visible"),
            ("set_color", "set_color"),
            ("get_value", "get_value"),
            ("remove", "remove_widget"),
        ],
    ),
];

#[test]
fn should_give_the_script_window_classes_the_games_method_tables() {
    let container = greyscript_meta::container();

    for (class_id, own_methods) in GUI_CLASS_METHODS {
        let signature = container.signature(class_id).expect(class_id);
        let adds = GUI_ADD_METHODS
            .iter()
            .filter(|_| class_id != "widget")
            .map(|&name| (name, name));
        let expected: Vec<(&str, &str)> = adds.chain(own_methods.iter().copied()).collect();
        let methods: Vec<(&str, &str)> = signature
            .definitions()
            .iter()
            .map(|(key, definition)| {
                let function = definition.as_function().expect(key);

                (key.as_str(), function.id())
            })
            .collect();

        assert_eq!(signature.class_id(), Some(class_id));
        assert_eq!(signature.extends(), Some("map"));
        assert_eq!(methods, expected, "{class_id}");
    }
}

#[test]
fn should_give_each_script_window_intrinsic_a_global_with_a_typed_self() {
    let general = greyscript_meta::container()
        .signature("general")
        .expect("general")
        .definitions();
    let global = |name: &str| {
        let function = general
            .get(name)
            .and_then(|definition| definition.as_function());
        let function = function.unwrap_or_else(|| panic!("no global {name}"));
        let self_types: Vec<String> = function.arguments()[0]
            .types()
            .iter()
            .map(ToString::to_string)
            .collect();
        let returns: Vec<String> = function.returns().iter().map(ToString::to_string).collect();

        (self_types, returns)
    };

    assert_eq!(
        global("add_list"),
        (
            vec!["window".to_owned(), "container".to_owned()],
            vec!["widget".to_owned(), "string".to_owned(), "null".to_owned()]
        )
    );
    assert_eq!(
        global("add_row").1,
        [
            "container".to_owned(),
            "string".to_owned(),
            "null".to_owned()
        ]
    );
    assert_eq!(global("show_window").0, ["window".to_owned()]);
    assert_eq!(global("set_text").0, ["widget".to_owned()]);
    assert_eq!(
        global("remove_widget"),
        (
            vec!["container".to_owned(), "widget".to_owned()],
            vec!["number".to_owned(), "null".to_owned()]
        )
    );
    assert_eq!(
        global("wait_event").1,
        ["windowEvent".to_owned(), "null".to_owned()]
    );
    assert!(general.get("create_window").is_some_and(|definition| {
        definition.has_tag("ssh incompatible")
            && definition
                .as_function()
                .is_some_and(|function| function.returns()[0].to_string() == "window")
    }));
}

/// `GuiState.cs` `TakeEvent` defines the event map.
#[test]
fn should_describe_the_keys_of_the_event_map() {
    let container = greyscript_meta::container();
    let event = container.signature("windowEvent").expect("windowEvent");
    let keys: Vec<(&str, String)> = event
        .definitions()
        .iter()
        .map(|(key, definition)| (key.as_str(), definition.type_meta().to_string()))
        .collect();

    assert_eq!(event.extends(), Some("map"));
    assert_eq!(event.class_id(), None);
    assert_eq!(
        keys,
        [
            ("type", "string".to_owned()),
            ("id", "string|null".to_owned()),
            ("values", "map<string,string|number>".to_owned())
        ]
    );
}
