use greybel_terminal_extension::{Command, RegionLayout, SceneKind, SceneModel, SceneRectangle};
use greyhack_terminal_text::TerminalView;
use text_mesh_core::{LineLimits, LineSplitRule};

use crate::support::view::{HEIGHT, WIDTH, create_output, create_view};

#[test]
fn should_follow_the_end_of_the_output() {
    let mut view = TerminalView::new(WIDTH, HEIGHT);

    view.set_text(&create_output(40));

    assert_eq!(
        (view.scroll(), view.is_following()),
        (view.content_height() - HEIGHT, true)
    );
}

#[test]
fn should_start_at_the_top_while_the_output_fits() {
    let mut view = TerminalView::new(WIDTH, HEIGHT);

    view.set_text(&create_output(2));

    assert_eq!((view.scroll(), view.is_following()), (0.0, true));
}

#[test]
fn should_stay_where_it_was_scrolled_to_while_the_output_grows() {
    let mut view = create_view(&create_output(40));

    view.scroll_by(-200.0);

    let scroll_position = view.scroll();

    view.set_text(&create_output(60));

    assert_eq!(
        (view.scroll(), view.is_following()),
        (scroll_position, false)
    );
}

#[test]
fn should_follow_again_once_scrolled_to_the_end() {
    let mut view = create_view(&create_output(40));

    view.scroll_by(-200.0);
    view.scroll_by(500.0);

    view.set_text(&create_output(60));

    assert_eq!(
        (view.scroll(), view.is_following()),
        (view.content_height() - HEIGHT, true)
    );
}

#[test]
fn should_not_scroll_above_the_output() {
    let mut view = create_view(&create_output(40));

    view.scroll_by(-1.0e6);

    assert_eq!((view.scroll(), view.is_following()), (0.0, false));
}

#[test]
fn should_split_the_output_into_the_games_terminal_lines() {
    let long = "x".repeat(300);

    let view = create_view(&format!("a\nb\n{long}"));

    assert_eq!(view.line_count(), 4);
}

#[test]
fn should_draw_grown_output_as_if_laid_out_at_once() {
    let mut view = create_view(&create_output(30));

    view.set_text(&create_output(50));

    assert_eq!(view.meshes(), create_view(&create_output(50)).meshes());
}

#[test]
fn should_move_the_lines_after_one_changing_its_height() {
    let mut view = create_view(&create_output(30));
    let taller = create_output(30).replacen("line</color> 5", "<size=40>tall</size>", 1);

    view.set_text(&taller);

    assert_eq!(
        (view.content_height(), view.meshes()),
        (
            create_view(&taller).content_height(),
            create_view(&taller).meshes()
        )
    );
}

#[test]
fn should_lay_the_lines_out_again_at_a_new_width() {
    let text = format!("{} {}", "word".repeat(60), create_output(10));
    let mut view = create_view(&text);

    view.resize(400.0, HEIGHT);

    let mut fresh = TerminalView::new(400.0, HEIGHT);

    fresh.set_text(&text);
    assert_eq!(
        (view.content_height(), view.meshes()),
        (fresh.content_height(), fresh.meshes())
    );
}

#[test]
fn should_draw_only_the_lines_in_and_near_sight() {
    let near = create_view(&create_output(20));

    let far = create_view(&create_output(400));

    let quads = |view: &TerminalView| {
        view.meshes()
            .iter()
            .map(text_mesh_webgl::Mesh::vertex_count)
            .sum::<usize>()
    };

    assert!(
        quads(&far) <= 2 * quads(&near),
        "{} vs {}",
        quads(&far),
        quads(&near)
    );
}

#[test]
fn should_split_long_lines_by_its_split_rule() {
    let text = "<color=#ff0000>x</color>".repeat(250);
    let mut view = TerminalView::new(WIDTH, HEIGHT);

    view.set_text(&text);

    let game_lines = view.line_count();

    view.set_split_rule(LineSplitRule::Limits(LineLimits::BEFORE_TAG_LIMIT));
    view.set_text(&text);

    assert_eq!((game_lines, view.line_count()), (34, 1));
}

#[test]
fn should_fit_the_newest_line_in_the_smallest_text_area_beside_a_region() {
    let mut model = SceneModel::default();

    for command in [
        Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 100,
            },
            scale: 4.0,
            background: 0xff,
        },
        Command::Show,
    ] {
        model.apply(&command).expect("a scene command");
    }

    let region = model.region_layout().region_for(WIDTH, 200.0);
    let mut view = TerminalView::new(WIDTH, 200.0);

    view.set_text(&create_output(40));
    view.resize(WIDTH, region.text_height);

    let line = view.lines().last().expect("a line");
    let top = line.top() - view.scroll();

    assert_eq!(region.text_height, RegionLayout::MIN_TEXT_HEIGHT);
    assert!(
        top >= 0.0 && top + line.layout().height <= region.text_height,
        "the newest line spans {top} to {} of a {}-pixel text area",
        top + line.layout().height,
        region.text_height
    );
}
