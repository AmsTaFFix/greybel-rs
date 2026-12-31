use text_mesh_core::{Length, Run};

use crate::support::{BASE_SIZE, find_style, parse, parse_pen_moves, parse_plain_text};

#[test]
fn should_move_the_pen_to_a_position_in_pixels() {
    let text = "a<pos=4.95>b";
    let result = parse_pen_moves(text);

    assert_eq!(result, ["pos 4.95px"]);
}

#[test]
fn should_read_a_position_in_font_units_at_the_current_size() {
    let text = "<size=10><pos=2em>a";
    let result = parse_pen_moves(text);

    assert_eq!(result, ["pos 20.00px"]);
}

#[test]
fn should_keep_a_position_in_percent_of_the_width() {
    let text = "<pos=50%>a";
    let result = parse_pen_moves(text);

    assert_eq!(result, ["pos 50.00%"]);
}

#[test]
fn should_read_a_position_without_digits_as_zero_as_the_game_does() {
    let text = "<pos=x>a";
    let result = (parse_plain_text(text), parse_pen_moves(text));

    assert_eq!(result, ("a".to_owned(), vec!["pos 0.00px".to_owned()]));
}

#[test]
fn should_hide_a_closing_position_without_moving() {
    let text = "a</pos>b";
    let result = (parse_plain_text(text), parse_pen_moves(text));

    assert_eq!(result, ("ab".to_owned(), Vec::<String>::new()));
}

#[test]
fn should_add_a_space_in_pixels_or_font_units() {
    let text = "a<space=3>b<space=0.5em>c";
    let result = parse_pen_moves(text);

    assert_eq!(result, ["space 3.00px", "space 10.00px"]);
}

#[test]
fn should_show_a_space_in_percent_as_text() {
    let text = "<space=5%>a";
    let result = parse_plain_text(text);

    assert_eq!(result, text);
}

#[test]
fn should_offset_the_baseline_in_font_units_of_the_current_size() {
    let text = "<voffset=-0.35em>a</voffset>b";
    let result = [find_style(text, "a"), find_style(text, "b")]
        .map(|style| format!("{:.2}", style.vertical_offset / BASE_SIZE));

    assert_eq!(result, ["-0.35", "0.00"]);
}

#[test]
fn should_replace_an_offset_with_the_next_one() {
    let text = "<voffset=-0.35em><voffset=-0.7em>a";
    let result = format!("{:.2}", find_style(text, "a").vertical_offset / BASE_SIZE);

    assert_eq!(result, "-0.70");
}

#[test]
fn should_rotate_the_following_characters() {
    let text = "<rotate=90>a<rotate=0>b";
    let result = [find_style(text, "a"), find_style(text, "b")].map(|style| style.rotation);

    assert_eq!(result, [90.0, 0.0]);
}

#[test]
fn should_let_rotate_and_scale_replace_each_other() {
    let text = "<rotate=90><scale=1.5>a<rotate=45>b";
    let result =
        [find_style(text, "a"), find_style(text, "b")].map(|style| (style.rotation, style.scale));

    assert_eq!(result, [(0.0, 1.5), (45.0, 1.0)]);
}

#[test]
fn should_clear_rotation_and_scale_with_either_closing_tag() {
    let text = "<rotate=90>a</scale>b";
    let result = find_style(text, "b");

    assert_eq!((result.rotation, result.scale), (0.0, 1.0));
}

#[test]
fn should_parse_a_prompt_drawn_with_positions_offsets_and_rotation() {
    let text =
        "<pos=4.95>——<voffset=-0.35em><pos=0><rotate=90>—<rotate=0><pos=4.95><voffset=-1.4em>—$";
    let shape: Vec<String> = parse(text)
        .runs
        .iter()
        .map(|run| match run {
            Run::Text { text, style } => format!(
                "{text}@{:.2}/{}",
                style.vertical_offset / BASE_SIZE,
                style.rotation
            ),
            Run::Position {
                x: Length::Pixels(x),
            } => format!("pos {x:.2}"),
            other => format!("{other:?}"),
        })
        .collect();

    assert_eq!(
        shape,
        [
            "pos 4.95",
            "——@0.00/0",
            "pos 0.00",
            "—@-0.35/90",
            "pos 4.95",
            "—$@-1.40/0"
        ]
    );
}
