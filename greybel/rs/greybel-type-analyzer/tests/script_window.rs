use greybel_type_analyzer::{Analyzer, DiagnosticKind, Dialect};

use crate::support::diagnostics::messages_of_kind;
use crate::support::features::completions;
use crate::support::script_window::{ADD_METHODS, hovers, labels_at, labels_with_prefix};
use crate::support::{PATH, greyscript_globals, parse_markers, uri, with_document};

#[test]
fn should_complete_the_ten_add_methods_of_a_window() {
    let labels = labels_at("w = create_window(\"Example\")\nw.add_|");

    assert_eq!(labels_with_prefix(&labels, &["add_"]), ADD_METHODS);
    assert_eq!(
        labels_with_prefix(&labels, &["show", "close", "wait_", "poll_", "set_"]),
        ["show", "close", "wait_event", "poll_event"]
    );
}

#[test]
fn should_complete_the_methods_of_containers_and_widgets() {
    let container = labels_at("w = create_window(\"Example\")\nrow = w.add_row(\"row\")\nrow.|");
    let widget = labels_at("w = create_window(\"Example\")\nok = w.add_button(\"ok\")\nok.|");
    let prefixes = ["add_", "set_", "get_", "show", "close", "wait_", "poll_"];

    assert_eq!(
        labels_with_prefix(&container, &prefixes),
        [ADD_METHODS.as_slice(), &["set_color", "set_visible"]].concat()
    );
    assert_eq!(
        labels_with_prefix(&widget, &prefixes),
        [
            "set_text",
            "set_value",
            "set_items",
            "set_enabled",
            "set_visible",
            "set_color",
            "get_value"
        ]
    );
}

#[test]
fn should_hover_the_signatures_with_the_returned_strings() {
    let hovers = hovers(
        "w = create_w|indow(\"Example\")\nlabel = w.add_l|abel(\"name\")\nlabel.set_t|ext(\"Name:\")\nset_t|ext(label, \"Name:\")\nevent = w.wait_e|vent",
    );
    let texts: Vec<&str> = hovers.iter().map(|(text, _)| text.as_str()).collect();
    let description = |index: usize| hovers[index].1.as_deref().unwrap_or_default();

    assert_eq!(
        texts,
        [
            "create_window: function(title: string, width: number = 400, height: number = 300): window or string or null",
            "add_label: function(id: string, text: string = \"\"): widget or string or null",
            "set_text: function(text: string): number or string or null",
            "set_text: function(self: widget, text: string): number or string or null",
            "wait_event: function(): windowEvent or null",
        ]
    );
    assert!(description(0).contains("`\"create_window: Invalid arguments\"`"));
    assert!(description(1).contains("`\"add_label: Invalid arguments\"`"));
    assert!(description(2).contains("`\"set_text: Invalid arguments\"`"));
    assert!(description(3).contains("`\"set_text: Invalid arguments\"`"));
    assert!(description(4).contains("call [show](#WINDOW_SHOW) first"));
    assert!(
        description(4).contains("`type` is `\"click\"`, `\"submit\"`, `\"change\"` or `\"close\"`")
    );
}

#[test]
fn should_type_the_results_of_the_script_window_api() {
    let source = "w = create_window(\"Example\")\nrow = w.add_row(\"row\")\nlabel = row.add_label(\"name\")\nset = label.set_text(\"Name:\")\nif typeof(label) == \"widget\" then removed = label.remove\nvalue = label.get_value\nevent = poll_event(w)";

    let types = greyscript_globals(
        source,
        &["w", "row", "label", "set", "removed", "value", "event"],
    );

    assert_eq!(
        types,
        [
            "null or string or window",
            "container or null or string",
            "null or string or widget",
            "null or number or string",
            "null or number",
            "null or number or string",
            "null or windowEvent"
        ]
    );
}

#[test]
fn should_narrow_typeof_to_the_script_window_classes() {
    let source = "x = get_custom_object.value\nif typeof(x) == \"window\" then a = x\nif typeof(x) == \"container\" then b = x\nif typeof(x) == \"widget\" then c = x\nw = create_window(\"Example\")\nif typeof(w) == \"window\" then d = w\nif typeof(w) != \"window\" then e = w\nswitch typeof(x)\n  case \"widget\"\n    f = x\nend switch";

    let types = greyscript_globals(source, &["a", "b", "c", "d", "e", "f"]);

    assert_eq!(
        types,
        [
            "window",
            "container",
            "widget",
            "window",
            "null or string",
            "widget"
        ]
    );
}

#[test]
fn should_not_find_widget_methods_on_a_container() {
    let source = "x = get_custom_object.value\nif typeof(x) == \"container\" then color = x.set_color(\"#FF0000\")\nif typeof(x) == \"container\" then text = x.set_text(\"a\")";

    let types = greyscript_globals(source, &["text", "color"]);

    assert_eq!(types, ["unknown", "null or number or string"]);
}

#[test]
fn should_report_a_user_class_named_like_a_script_window_type() {
    let source = "class window\n  x = 0\nend class\nclass Window\nend class\nv = get_custom_object.value\nif typeof(v) == \"window\" then a = v";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::DuplicateDeclaration),
        [(1, "\"window\" is the name of an API type.".to_owned())]
    );
    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::AmbiguousTypeof),
        []
    );
    assert_eq!(
        crate::support::globals_in(&workspace, PATH, &["a"]),
        ["window"]
    );
}

#[test]
fn should_accept_variables_named_like_the_script_window_types() {
    let source = "window = create_window(\"Example\")\ncontainer = window.add_row(\"row\")\nwidget = container.add_label(\"name\")\nwidget.set_text(\"Name:\")\nwindow.show";
    let workspace = with_document(Dialect::GreyScript, source);

    let diagnostics: Vec<(DiagnosticKind, u32)> = Analyzer::new(&workspace)
        .diagnostics(&uri(PATH))
        .into_iter()
        .map(|diagnostic| (diagnostic.kind, diagnostic.range.start.line))
        .collect();

    assert_eq!(diagnostics, []);
    assert_eq!(
        greyscript_globals(source, &["widget"]),
        ["null or string or widget"]
    );
}

#[test]
fn should_read_the_event_keys_before_the_map_methods() {
    let source = "w = create_window(\"Login\")\nw.add_input(\"user\")\nw.add_input(\"pass\", \"\", 1)\nw.show\nevent = w.wait_event\nif event != null and event.type == \"click\" then shell = get_shell(event.values.user, event.values.pass)\nvalues = event.values\nuser = event.values.user\nindexed = event[\"values\"][\"user\"]\nid = event.id";
    let workspace = with_document(Dialect::GreyScript, source);

    let diagnostics: Vec<(DiagnosticKind, u32)> = Analyzer::new(&workspace)
        .diagnostics(&uri(PATH))
        .into_iter()
        .map(|diagnostic| (diagnostic.kind, diagnostic.range.start.line))
        .collect();

    assert_eq!(diagnostics, []);
    assert_eq!(
        crate::support::globals_in(&workspace, PATH, &["values", "user", "indexed", "id"]),
        [
            "map<string,number or string>",
            "number or string",
            "number or string",
            "null or string"
        ]
    );
}

#[test]
fn should_hover_and_complete_the_event_keys() {
    let hovers = hovers(
        "w = create_window(\"Example\")\nevent = w.wait_event\nuser = event.val|ues.user\nkind = event.ty|pe",
    );
    let (source, positions) =
        parse_markers("w = create_window(\"Example\")\nevent = w.wait_event\nevent.|");
    let items = completions(&with_document(Dialect::GreyScript, &source), positions[0]);
    let keys: Vec<(&str, &str)> = items
        .iter()
        .filter(|(label, _, _)| ["type", "id", "values"].contains(&label.as_str()))
        .map(|(label, _, detail)| (label.as_str(), detail.as_str()))
        .collect();

    assert_eq!(
        hovers
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>(),
        ["values: map<string,number or string>", "type: string"]
    );
    assert_eq!(
        keys,
        [
            ("type", "string"),
            ("id", "null or string"),
            ("values", "map<string,number or string>")
        ]
    );
}

#[test]
fn should_narrow_an_event_as_a_map() {
    let source = "w = create_window(\"Example\")\nevent = w.poll_event\nif typeof(event) == \"map\" then a = event\nif typeof(event) != \"map\" then b = event";

    assert_eq!(
        greyscript_globals(source, &["a", "b"]),
        ["windowEvent", "null"]
    );
}

#[test]
fn should_still_report_unknown_members_next_to_the_event_keys() {
    let source =
        "w = create_window(\"Example\")\nevent = w.wait_event\nlength = event.values.user.size";
    let workspace = with_document(Dialect::GreyScript, source);

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::UnknownMember),
        [(
            3,
            "Cannot find \"size\" in number or string values.".to_owned()
        )]
    );
}
