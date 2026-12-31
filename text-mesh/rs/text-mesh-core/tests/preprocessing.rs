use text_mesh_core::{Color, Run};

use crate::support::{find_style, parse, parse_plain_text};

#[test]
fn should_break_the_line_at_br_keeping_the_style() {
    let text = "<b>a<br>b";
    let runs: Vec<String> = parse(text)
        .runs
        .into_iter()
        .map(|run| match run {
            Run::Text { text, style } => format!("{text}:{}", style.bold),
            Run::LineBreak => "|".to_owned(),
            _ => "other".to_owned(),
        })
        .collect();

    assert_eq!(runs, ["a:true", "|", "b:true"]);
}

#[test]
fn should_replace_br_in_any_case_and_skip_four_characters() {
    let text = "a<BR>b<br=x>c";
    let result = parse_plain_text(text);

    assert_eq!(result, "a\nb\nx>c");
}

#[test]
fn should_keep_a_br_at_the_end_of_the_text() {
    let text = "a<br";
    let result = parse_plain_text(text);

    assert_eq!(result, "a<br");
}

#[test]
fn should_replace_br_inside_noparse() {
    let text = "<noparse>a<br>b</noparse>";
    let result = parse_plain_text(text);

    assert_eq!(result, "a\nb");
}

#[test]
fn should_replace_the_space_tags() {
    let text = "a<nbsp>b<zwsp>c";
    let result = parse_plain_text(text);

    assert_eq!(result, "a\u{a0}b\u{200b}c");
}

#[test]
fn should_drop_an_unmatched_closing_style_and_show_an_unknown_style_as_text() {
    let text = "a</style>b<style=H4>c";
    let result = parse_plain_text(text);

    assert_eq!(result, "ab<style=H4>c");
}

#[test]
fn should_insert_the_tags_of_a_style_from_the_games_style_sheet() {
    let text = "<style=h1>a</style>b";
    let result = (
        parse_plain_text(text),
        find_style(text, "a"),
        find_style(text, "b"),
    );

    assert_eq!(
        (
            result.0.as_str(),
            result.1.bold,
            result.1.size,
            result.1.color,
            result.2.bold,
            result.2.size
        ),
        (
            "*a*b",
            true,
            40.0,
            Color::new(0x40, 0xff, 0x80, 255),
            false,
            20.0
        )
    );
}

#[test]
fn should_read_the_escapes_in_a_style() {
    let text = "<style=Escaped>b";
    let result = parse_plain_text(text);

    assert_eq!(result, "A\nb");
}

#[test]
fn should_show_a_style_as_text_without_a_style_sheet() {
    let assets = text_mesh_core::TextAssetTable::EMPTY;
    let component = text_mesh_core::TextComponent::new(Color::WHITE, 20.0, &assets);
    let result = component.parse("<style=H1>a</style>").to_plain_text();

    assert_eq!(result, "<style=H1>a");
}

#[test]
fn should_close_nested_styles_in_reverse_order() {
    let text = "<style=\"C3\"><style=C1>a</style>b</style>c";
    let result = ["a", "b", "c"].map(|part| find_style(text, part).color);

    assert_eq!(
        result,
        [
            Color::new(0xff, 0xff, 0x40, 255),
            Color::new(0x80, 0xa0, 0xff, 255),
            Color::WHITE
        ]
    );
}

#[test]
fn should_end_the_text_at_a_null_character() {
    let text = "a\0b";
    let result = parse_plain_text(text);

    assert_eq!(result, "a");
}
