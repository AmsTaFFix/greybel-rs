use crate::support::{find_style, parse_plain_text};

#[test]
fn should_hide_an_accepted_tag() {
    let text = "<b>bold</b>";
    let result = parse_plain_text(text);

    assert_eq!(result, "bold");
}

#[test]
fn should_show_an_unknown_tag_as_text() {
    let text = "<foo>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "<foo>x");
}

#[test]
fn should_show_a_mixed_case_tag_as_text() {
    let text = "<Color=red>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "<Color=red>x");
}

#[test]
fn should_accept_an_uppercase_tag() {
    let text = "<COLOR=red>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "x");
}

#[test]
fn should_accept_one_attribute_after_the_name() {
    let text = "<b c>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "x");
}

#[test]
fn should_show_a_tag_with_a_second_space_in_a_name_as_text() {
    let text = "<b c d>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "<b c d>x");
}

#[test]
fn should_accept_a_tag_of_127_characters_between_its_brackets() {
    let text = format!("<link={}>x", "a".repeat(122));
    let result = parse_plain_text(&text);

    assert_eq!(result, "x");
}

#[test]
fn should_show_a_tag_of_128_characters_between_its_brackets_as_text() {
    let text = format!("<link={}>x", "a".repeat(123));
    let result = parse_plain_text(&text);

    assert_eq!(result, text);
}

#[test]
fn should_show_an_opening_bracket_inside_a_tag_as_text() {
    let text = "<b<i>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "<bx");
}

#[test]
fn should_show_tags_inside_noparse_as_text() {
    let text = "<noparse><b>x</b></noparse>y";
    let result = parse_plain_text(text);

    assert_eq!(result, "<b>x</b>y");
}

#[test]
fn should_not_style_text_inside_noparse() {
    let text = "<noparse><b>x</b></noparse>";
    let style = find_style(text, "x");

    assert!(!style.bold);
}

#[test]
fn should_hide_a_closing_noparse_outside_noparse() {
    let text = "a</noparse>b";
    let result = parse_plain_text(text);

    assert_eq!(result, "ab");
}

#[test]
fn should_show_closing_tags_the_game_has_no_case_for_as_text() {
    let text = "</alpha></space></page></sprite></margin-left>";
    let result = parse_plain_text(text);

    assert_eq!(result, text);
}

#[test]
fn should_hide_a_lowercase_closing_a_only() {
    let text = "</a></A>";
    let result = parse_plain_text(text);

    assert_eq!(result, "</A>");
}

#[test]
fn should_hide_table_rows_and_headers_but_not_cells() {
    let text = "<tr><th></th></tr></table><td><table>";
    let result = parse_plain_text(text);

    assert_eq!(result, "<td><table>");
}

#[test]
fn should_show_a_tag_without_its_required_value_as_text() {
    let text = "<size>x";
    let result = parse_plain_text(text);

    assert_eq!(result, "<size>x");
}

#[test]
fn should_show_a_tag_with_more_than_eight_attributes_as_text() {
    let text = "<b a=1 b=2 c=3 d=4 e=5 f=6 g=7 h=8>x";
    let result = parse_plain_text(text);

    assert_eq!(result, text);
}

#[test]
fn should_accept_only_fonts_of_the_assets() {
    let text = "<font=default>a</font><font=\"liberationsans sdf\">b</font><font=\"Roboto\">c";
    let result = parse_plain_text(text);

    assert_eq!(result, "ab<font=\"Roboto\">c");
}

#[test]
fn should_accept_a_font_with_a_material_of_the_assets() {
    let text = "<font=\"LiberationSans SDF\" material=\"LiberationSans SDF - Outline\">a<font=\"LiberationSans SDF\" material=\"Glow\">b";
    let result = parse_plain_text(text);

    assert_eq!(result, "a<font=\"LiberationSans SDF\" material=\"Glow\">b");
}

#[test]
fn should_accept_only_materials_of_the_assets() {
    let text = "<material=\"SourceCodePro-Regular SDF\">a<material=\"LiberationSans SDF\">b";
    let result = parse_plain_text(text);

    assert_eq!(result, "a<material=\"LiberationSans SDF\">b");
}

#[test]
fn should_accept_only_known_alignments() {
    let text = "<align=center>a</align><align=Center>b";
    let result = parse_plain_text(text);

    assert_eq!(result, "a<align=Center>b");
}
