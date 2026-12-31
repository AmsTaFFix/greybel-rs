use greyhack_script_window::{DisplayItem, HitPart, HitTarget, Key};

use crate::support::raster::{find_region, widget};
use crate::support::{gallery, login_form, open, verify_png};

#[test]
fn should_draw_the_login_form() {
    let host = open(&login_form());

    verify_png("login", &host.window().expect("the window").draw(1.0));
}

#[test]
fn should_draw_every_widget() {
    let host = open(&gallery());

    verify_png("gallery", &host.window().expect("the window").draw(1.0));
}

#[test]
fn should_draw_at_twice_the_pixels() {
    let host = open(&login_form());
    let image = host.window().expect("the window").draw(2.0);

    // The 400 by 300 window with the 8 unit glow around it.
    assert_eq!((image.width, image.height), (832, 632));
    verify_png("login-2x", &image);
}

#[test]
fn should_draw_states_and_the_open_dropdown() {
    let mut host = open(&login_form());
    let close = find_region(&host, &HitPart::Close);
    let mode = find_region(&host, &widget("mode"));

    host.key_down(Key::Tab, false);
    host.key_down(Key::Tab, false);
    host.pointer_move(close);
    verify_png("login-edit", &host.window().expect("the window").draw(1.0));

    host.pointer_down(mode);
    host.pointer_up(mode);
    host.pointer_move(find_region(
        &host,
        &HitPart::PopupItem {
            id: "mode".to_owned(),
            index: 1,
        },
    ));
    verify_png(
        "login-dropdown",
        &host.window().expect("the window").draw(1.0),
    );
}

#[test]
fn should_hit_the_topmost_region() {
    let mut host = open(&login_form());
    let window = host.window().expect("the window");
    let ok = find_region(&host, &widget("ok"));

    assert_eq!(window.describe(window.hit_test(ok)), widget("ok"));
    assert_eq!(
        window.hit_test(find_region(&host, &HitPart::Close)),
        HitTarget::Close
    );
    assert_eq!(
        window.describe(window.hit_test([200.0, 290.0])),
        HitPart::Body
    );
    assert_eq!(window.hit_test([200.0, 10.0]), HitTarget::Title);

    let mode = find_region(&host, &widget("mode"));

    host.pointer_down(mode);
    host.pointer_up(mode);

    let window = host.window().expect("the window");

    assert_eq!(window.hit_test([200.0, 10.0]), HitTarget::Blocker);
}

#[test]
fn should_place_the_editor_over_the_edited_field() {
    let mut host = open(&login_form());

    host.key_down(Key::Tab, false);
    host.key_down(Key::Tab, false);

    let list = host.window().expect("the window").display_list();
    let editor = list.editor.expect("an editor");

    assert_eq!(
        (
            editor.id.as_str(),
            editor.text.as_str(),
            editor.caret,
            editor.is_password
        ),
        ("pass", "secret", 6, true)
    );
    assert_eq!(list.focus, ["user", "pass", "remember", "mode", "ok"]);
}

#[test]
fn should_leave_the_edited_text_to_a_native_editor() {
    let mut host = open(&login_form());
    let count_texts = |host: &greyhack_script_window::WindowHost| {
        host.window()
            .expect("the window")
            .display_list()
            .items
            .iter()
            .filter(|item| matches!(item, DisplayItem::Text { text, .. } if text == "bob"))
            .count()
    };

    host.key_down(Key::Tab, false);

    assert_eq!(count_texts(&host), 1);

    host.set_editor_native(true);

    assert_eq!(count_texts(&host), 0);
    assert!(
        host.window()
            .expect("the window")
            .display_list()
            .editor
            .is_some()
    );
}
