use greybel_io::{Output, PrintOptions, TextScreen};
use greybel_terminal_extension::{Command, CommandBatch, SceneKind, SceneRectangle};

use crate::support::Harness;
use crate::support::terminal::{ScreenOutput, ScreenUpdate};

#[test]
fn should_show_printed_text_without_command_lines() {
    let mut harness = Harness::new();

    let update = harness.print(&format!(
        "one\n{}\ntwo",
        CommandBatch::write_commands(&[Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 1
            },
            scale: 1.0,
            background: 0xff
        }])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "one\ntwo".into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_show_a_failing_command_as_its_error_line_once() {
    let mut harness = Harness::new();

    let update = harness.print(&format!(
        "before\n{}\nafter",
        CommandBatch::write_commands(&[Command::Show])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "before\nterminal extension: command 0 (show): there is no scene\nafter"
                    .into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_redraw_the_screen_when_a_command_replaces_a_line() {
    let mut harness = Harness::new();

    harness.print("one\ntwo");

    let update = harness.print(&CommandBatch::write_commands(&[Command::ReplaceLine {
        index: 0,
        text: "done".to_owned(),
    }]));

    assert_eq!(
        update,
        ScreenUpdate::Redraw {
            text: "one\ndone\n".into(),
        }
    );
}

#[test]
fn should_keep_a_scene_of_earlier_output_for_later_commands() {
    let mut harness = Harness::new();

    harness.print(&CommandBatch::write_commands(&[Command::Scene {
        kind: SceneKind::Flat,
        area: SceneRectangle {
            x: 0.0,
            y: 0.0,
            width: 1,
            height: 1,
        },
        scale: 1.0,
        background: 0xff,
    }]));

    let update = harness.print(&format!(
        "{}\nshown",
        CommandBatch::write_commands(&[Command::Show])
    ));

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Print {
                text: "shown".into(),
                new_line: true,
                replace: false,
            }],
        }
    );
}

#[test]
fn should_pass_clear_on_and_empty_the_screen() {
    let mut harness = Harness::new();

    harness.print("one");

    let update = harness.show(vec![ScreenOutput::Clear]);

    assert_eq!(
        update,
        ScreenUpdate::Append {
            changes: vec![ScreenOutput::Clear],
        }
    );
}

#[test]
fn should_read_the_screen_as_output_that_recreates_the_scene_of_output_before_a_clear() {
    let mut harness = Harness::new();

    harness.print(&CommandBatch::write_commands(&[
        Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 1,
            },
            scale: 1.0,
            background: 0xff,
        },
        Command::Show,
    ]));
    harness.print("before");
    harness.show(vec![ScreenOutput::Clear]);
    harness.print("after");

    let mut screen = TextScreen::default();

    for entry in harness.read_screen() {
        match entry {
            ScreenOutput::Print {
                text,
                new_line,
                replace,
            } => screen.apply(&[Output::Print {
                text,
                options: PrintOptions { new_line, replace },
                original: None,
            }]),
            ScreenOutput::Clear => screen.clear(),
        }
    }

    assert_eq!(screen.lines(), ["after", ""]);
    assert!(screen.scene_model().region_layout().scene.is_some());
}
