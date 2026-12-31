use crate::support::render_with_layout;

#[test]
fn should_wrap_words_at_the_width() {
    let text = "one two three four";
    let result = render_with_layout(text, 10);

    assert_eq!(result, "one two\nthree four");
}

#[test]
fn should_break_a_word_longer_than_the_width() {
    let text = "abcdefghijkl";
    let result = render_with_layout(text, 8);

    assert_eq!(result, "abcdefgh\nijkl");
}

#[test]
fn should_indent_a_line_by_its_margin() {
    let text = "<margin=20%>ab</margin>";
    let result = render_with_layout(text, 20);

    assert_eq!(result, "    ab");
}

#[test]
fn should_align_a_line_to_the_right() {
    let text = "<align=right>ab";
    let result = render_with_layout(text, 10);

    assert_eq!(result, "        ab");
}

#[test]
fn should_space_monospaced_characters_apart() {
    let text = "<mspace=3em>ab";
    let result = render_with_layout(text, 20);

    assert_eq!(result, "  a    b");
}

#[test]
fn should_draw_a_caret_over_the_cell_it_does_not_advance_past() {
    let text = "a<sprite=0>bc";
    let result = render_with_layout(text, 20);

    assert_eq!(result, "a█c");
}
