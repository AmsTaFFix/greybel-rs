use greyhack_script_window::{GuiEventType, GuiWidgetType, Key};

use crate::support::focus::{edit, form, ids, rect, selection, tab};
use crate::support::{add, set};

#[test]
fn should_link_the_interactable_focusables_depth_first() {
    let host = form();

    assert_eq!(
        host.window().expect("the window").focus_order(),
        ["first", "name", "check", "drop", "notes"]
    );
}

#[test]
fn should_tab_through_the_links_with_wrap() {
    let mut host = form();

    assert_eq!(
        tab(&mut host, 6, false),
        ids(&["first", "name", "check", "drop", "notes", "first"])
    );
    assert_eq!(tab(&mut host, 2, true), ids(&["notes", "drop"]));
}

#[test]
fn should_start_editing_an_input_tab_selects() {
    let mut host = form();

    tab(&mut host, 2, false);

    assert_eq!(edit(&host), Some("name".to_owned()));

    tab(&mut host, 1, false);

    assert_eq!(edit(&host), None);
}

#[test]
fn should_ignore_tab_while_the_window_has_no_focus() {
    let mut host = form();

    host.set_focus(false);

    assert_eq!(tab(&mut host, 1, false), [None]);

    host.set_focus(true);

    assert_eq!(tab(&mut host, 1, false), ids(&["first"]));
}

#[test]
fn should_keep_the_links_off_after_a_relink_without_focus() {
    let mut host = form();

    tab(&mut host, 1, false);
    host.set_focus(false);
    host.apply(&[add("late", GuiWidgetType::Button)], 0)
        .expect("the add");
    host.update(0);

    assert_eq!(tab(&mut host, 1, false), [None]);

    host.set_focus(true);

    assert_eq!(tab(&mut host, 1, false), ids(&["first"]));
}

#[test]
fn should_move_with_the_arrow_keys_unless_editing() {
    let mut host = form();

    tab(&mut host, 1, false);
    host.key_down(Key::Right, false);

    assert_eq!(
        (selection(&host), edit(&host)),
        (Some("name".to_owned()), Some("name".to_owned()))
    );

    host.key_down(Key::Right, false);

    assert_eq!(selection(&host), Some("name".to_owned()));

    host.key_down(Key::Escape, false);
    host.key_down(Key::Right, false);

    assert_eq!(selection(&host), Some("check".to_owned()));

    host.key_down(Key::Left, false);
    host.key_down(Key::Up, false);

    assert_eq!(selection(&host), Some("name".to_owned()));
}

#[test]
fn should_click_a_selected_button_with_enter_and_space() {
    let mut host = form();

    tab(&mut host, 1, false);
    host.key_down(Key::Enter, false);
    host.update(0);
    host.key_down(Key::Space, false);

    let events = host.update(200);

    assert_eq!(
        (events[0].id.as_deref(), events[0].kind),
        (Some("first"), GuiEventType::Click)
    );
}

#[test]
fn should_toggle_a_selected_checkbox_with_space() {
    let mut host = form();

    tab(&mut host, 3, false);
    host.key_down(Key::Space, false);

    let events = host.update(0);

    assert_eq!(
        (events[0].kind, events[0].find_value("check")),
        (GuiEventType::Change, Some("1"))
    );
}

#[test]
fn should_choose_a_dropdown_option_with_the_keys() {
    let mut host = form();

    tab(&mut host, 4, false);
    host.key_down(Key::Enter, false);
    host.key_down(Key::Down, false);
    host.key_down(Key::Enter, false);

    let events = host.update(0);

    assert_eq!(events[0].find_value("drop"), Some("1"));
    assert_eq!(selection(&host), Some("drop".to_owned()));
}

#[test]
fn should_submit_an_input_on_enter_and_break_a_text_area_line() {
    let mut host = form();

    tab(&mut host, 2, false);
    host.key_down(Key::End, false);
    host.type_text("!");
    host.key_down(Key::Enter, false);

    let events = host.update(0);

    assert_eq!(
        (events[0].kind, events[0].find_value("name")),
        (GuiEventType::Submit, Some("bob!"))
    );
    assert_eq!(
        (selection(&host), edit(&host)),
        (Some("name".to_owned()), None)
    );

    tab(&mut host, 3, false);
    host.type_text("a");
    host.key_down(Key::Enter, false);
    host.type_text("b");

    let window = host.window().expect("the window");

    assert_eq!(
        window.widget("notes").map(|widget| widget.input()),
        Some("a\nb")
    );
}

#[test]
fn should_select_the_text_a_tab_focuses_and_replace_it() {
    let mut host = form();

    tab(&mut host, 2, false);
    host.type_text("al");
    host.key_down(Key::Left, true);
    host.type_text("i");

    let window = host.window().expect("the window");

    assert_eq!(
        window.widget("name").map(|widget| widget.input()),
        Some("ai")
    );
}

#[test]
fn should_not_insert_a_tab_into_a_text_area() {
    let mut host = form();

    tab(&mut host, 5, false);
    host.type_text("a\tb");

    assert_eq!(edit(&host), Some("notes".to_owned()));
    assert_eq!(
        host.window()
            .and_then(|window| window.widget("notes"))
            .map(|widget| widget.input()),
        Some("ab")
    );

    host.key_down(Key::Tab, false);

    assert_eq!(selection(&host), Some("first".to_owned()));
}

#[test]
fn should_restore_the_text_on_escape() {
    let mut host = form();

    tab(&mut host, 2, false);
    host.key_down(Key::Backspace, false);
    host.type_text("x");
    host.key_down(Key::Escape, false);

    let window = host.window().expect("the window");

    assert_eq!(
        window.widget("name").map(|widget| widget.input()),
        Some("bob")
    );
}

#[test]
fn should_clear_the_selection_after_a_click() {
    let mut host = form();
    let button = rect(&host, "first");
    let centre = [
        button.x + button.width / 2.0,
        button.y + button.height / 2.0,
    ];

    tab(&mut host, 3, false);
    host.pointer_down(centre);

    assert_eq!(selection(&host), Some("first".to_owned()));

    host.pointer_up(centre);

    assert_eq!(selection(&host), None);
    assert_eq!(host.update(0)[0].id.as_deref(), Some("first"));
    assert_eq!(tab(&mut host, 1, false), ids(&["first"]));
}

#[test]
fn should_keep_a_clicked_input_selected() {
    let mut host = form();
    let field = rect(&host, "name");
    let centre = [field.x + 5.0, field.y + 5.0];

    host.pointer_down(centre);
    host.pointer_up(centre);

    assert_eq!(
        (selection(&host), edit(&host)),
        (Some("name".to_owned()), Some("name".to_owned()))
    );

    let title = rect(&host, "title");

    host.pointer_down([title.x + 1.0, title.y + 1.0]);

    assert_eq!(selection(&host), None);
}

#[test]
fn should_release_the_focus_of_a_disabled_or_hidden_widget() {
    let mut host = form();

    tab(&mut host, 3, false);
    host.apply(&[set("check").with_interactable(false)], 0)
        .expect("the disable");

    assert_eq!(selection(&host), None);

    host.update(0);

    assert_eq!(
        host.window().expect("the window").focus_order(),
        ["first", "name", "drop", "notes"]
    );

    tab(&mut host, 3, false);
    assert_eq!(selection(&host), Some("drop".to_owned()));

    host.apply(&[set("row").with_visible(false)], 0)
        .expect("the hide");

    assert_eq!(selection(&host), None);
}
