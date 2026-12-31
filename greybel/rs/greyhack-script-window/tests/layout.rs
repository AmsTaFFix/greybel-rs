use greyhack_script_window::Rect;

use crate::support::fixtures::ScriptWindowFixture;
use crate::support::parity::CaptureAreaTable;
use crate::support::{gallery, login_form, open, verify_json};

/// Every widget of every fixture where the game's capture of it put it, from the areas the capture test recorded in
/// `tests/fixtures/captures` (the dialog at 8, 8 in the image), within the pixel the capture rounds to.
#[test]
fn should_lay_out_the_fixtures_as_the_game() {
    let mut widget_mismatches = Vec::new();

    for fixture in ScriptWindowFixture::all() {
        for focus in fixture.focuses {
            let stem = fixture.stem(focus);
            let areas: CaptureAreaTable = serde_json::from_str(
                &std::fs::read_to_string(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("tests/fixtures/captures/{stem}.json")),
                )
                .expect("the capture's areas"),
            )
            .expect("the areas read");
            let host = fixture.open(focus);
            let snapshot = host.window().expect("the window").snapshot();

            for widget in areas.widgets.iter().filter(|widget| widget.is_visible) {
                let rect = snapshot
                    .widgets
                    .iter()
                    .find(|ours| ours.id == widget.id)
                    .and_then(|ours| ours.rect)
                    .map(|rect| {
                        Rect::new(
                            rect.x + areas.dialog[0],
                            rect.y + areas.dialog[1],
                            rect.width,
                            rect.height,
                        )
                    });
                let has_match = rect.is_some_and(|rect| {
                    [rect.x, rect.y, rect.width, rect.height]
                        .iter()
                        .zip(&widget.area)
                        .all(|(ours, game)| (ours - game).abs() < 1.0)
                });

                if !has_match {
                    widget_mismatches.push(format!(
                        "{stem} {}: {rect:?}, the game {:?}",
                        widget.id, widget.area
                    ));
                }
            }
        }
    }

    assert!(
        widget_mismatches.is_empty(),
        "{}",
        widget_mismatches.join("\n")
    );
}

#[test]
fn should_lay_out_the_login_form() {
    let host = open(&login_form());

    verify_json(
        "layout-login",
        &host.window().expect("the window").snapshot(),
    );
}

#[test]
fn should_lay_out_every_widget() {
    let host = open(&gallery());

    verify_json(
        "layout-gallery",
        &host.window().expect("the window").snapshot(),
    );
}

#[test]
fn should_list_what_to_draw() {
    let host = open(&login_form());

    verify_json(
        "display-login",
        &host.window().expect("the window").display_list(),
    );
}
