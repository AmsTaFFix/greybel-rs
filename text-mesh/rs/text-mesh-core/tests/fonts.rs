use text_mesh_core::{TextAssetTable, TextComponent};

use crate::support::{ASSETS, Color, create_component_with_color, find_style};

#[test]
fn should_set_the_font_of_the_following_text() {
    let text = "<font=\"LiberationSans SDF\">a</font>b";
    let result = [find_style(text, "a").font, find_style(text, "b").font];

    assert_eq!(result, [Some(0), None]);
}

#[test]
fn should_find_a_font_by_its_name_in_any_case() {
    let text = "<font=\"sourcecodepro-regular sdf\">a";
    let result = find_style(text, "a").font;

    assert_eq!(result, Some(1));
}

#[test]
fn should_go_back_to_the_component_font_with_default() {
    let text = "<font=\"LiberationSans SDF\"><font=default>a";
    let result = find_style(text, "a").font;

    assert_eq!(result, None);
}

#[test]
fn should_set_a_material_with_its_font() {
    let text = "<font=\"LiberationSans SDF\" material=\"LiberationSans SDF - Outline\">a";
    let style = find_style(text, "a");

    assert_eq!((style.font, style.material), (Some(0), Some(0)));
}

#[test]
fn should_keep_the_font_when_closing_a_material() {
    let text = "<font=\"LiberationSans SDF\"><material=\"SourceCodePro-Regular SDF\">a</material>b";
    let result =
        [find_style(text, "a"), find_style(text, "b")].map(|style| (style.font, style.material));

    assert_eq!(result, [(Some(0), Some(1)), (Some(0), None)]);
}

#[test]
fn should_close_a_material_with_a_closing_font_as_the_game_does() {
    let text = "<font=\"LiberationSans SDF\"><material=\"SourceCodePro-Regular SDF\">a</font>b";
    let result = find_style(text, "b");

    assert_eq!((result.font, result.material), (Some(0), None));
}

#[test]
fn should_show_fonts_and_materials_as_text_without_assets() {
    let assets = TextAssetTable::EMPTY;
    let component = TextComponent::new(Color::WHITE, 20.0, &assets);
    let text = "<font=\"LiberationSans SDF\">a<material=\"SourceCodePro-Regular SDF\">b";
    let result = component.parse(text).to_plain_text();

    assert_eq!(result, text);
}

#[test]
fn should_take_its_fonts_from_the_assets_it_is_given() {
    let mut assets = ASSETS.clone();

    assets.fonts.to_mut().push("Custom SDF".into());

    let component = create_component_with_color(Color::WHITE).with_assets(&assets);
    let result = component.parse("<font=\"Custom SDF\">a").runs.len();

    assert_eq!(result, 1);
}
