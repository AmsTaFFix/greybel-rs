use greyhack_terminal_text::{LineSplitRule, render_plain_text};

#[test]
fn should_remove_tags() {
    assert_eq!(
        render_plain_text(
            "<color=#FF0000>red</color> and <b>bold</b>",
            LineSplitRule::Game
        ),
        "red and bold"
    );
}

#[test]
fn should_retain_lines_and_text_that_is_not_a_tag() {
    assert_eq!(
        render_plain_text("a < b\n<i>c</i>", LineSplitRule::Game),
        "a < b\nc"
    );
}
