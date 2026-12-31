use text_mesh_core::Run;

use super::*;

#[path = "support/generator.rs"]
mod support;

#[test]
fn should_record_an_explicit_line_break() {
    let causes = support::create_layout(
        vec![
            Run::Text {
                text: "a".to_owned(),
                style: support::create_style(),
            },
            Run::LineBreak,
            Run::Text {
                text: "b".to_owned(),
                style: support::create_style(),
            },
        ],
        1000.0,
    );

    assert_eq!(causes, [LineCause::Start, LineCause::Explicit]);
}

#[test]
fn should_record_a_width_wrap() {
    let causes = support::create_layout(
        vec![Run::Text {
            text: "aaaaaa a".to_owned(),
            style: support::create_style(),
        }],
        40.0,
    );

    assert!(causes.contains(&LineCause::Wrap), "{causes:?}");
    assert!(!causes.contains(&LineCause::Explicit), "{causes:?}");
}
