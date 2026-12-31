use std::fmt::Write as _;

use greybel_terminal_extension::{Command, DockSide, SceneKind, SceneModel, SceneRectangle};
use greyhack_terminal_text::{TerminalImage, TerminalView};
use greyhack_text_mesh_assets::TERMINAL_THEME;

use crate::support::image::{CaptureSet, TOLERANCE};

#[test]
fn should_draw_the_terminal_the_way_text_mesh_pro_does() {
    let captures = CaptureSet::read();
    let mut report = String::new();
    let mut worst = 1.0_f64;

    for case in &captures.cases {
        let share = captures.matching_share(case);

        let _ = writeln!(report, "{share:.4} {}", case.source);

        worst = worst.min(share);
    }

    eprintln!("{report}");
    assert!(
        worst >= 0.995,
        "share of pixels within {TOLERANCE}/255 per case:\n{report}"
    );
}

#[test]
fn should_draw_text_outside_the_docked_region() {
    for side in [DockSide::Top, DockSide::Bottom] {
        let mut model = SceneModel::default();
        let background = TERMINAL_THEME.background;

        for command in [
            Command::Scene {
                kind: SceneKind::Flat,
                area: SceneRectangle {
                    x: 0.0,
                    y: 0.0,
                    width: 1,
                    height: 10,
                },
                scale: 4.0,
                background: u32::from_be_bytes([background.r, background.g, background.b, 0xff]),
            },
            Command::Show,
            Command::Dock { side },
        ] {
            model.apply(&command).expect("a scene command");
        }

        let mut view = TerminalView::new(200.0, 100.0);

        view.set_text("first\nsecond");

        let image = TerminalImage::draw_with_scene(&view, 1.0, &model.region_layout());
        let region = model.region_layout().region_for(200.0, 100.0);

        assert_eq!(region.height, 40.0);

        let rows = if side == DockSide::Top {
            0..40
        } else {
            60..100
        };

        for y in rows {
            for x in 0..200 {
                let offset = (y * 200 + x) * 4;

                assert_eq!(
                    &image.rgba[offset..offset + 4],
                    &[background.r, background.g, background.b, background.a],
                    "text entered the {side:?} region at {x},{y}"
                );
            }
        }

        let text_pixels = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| **pixel != [background.r, background.g, background.b, background.a])
            .count();

        assert!(text_pixels > 0);
    }
}

#[test]
fn should_hide_text_under_an_opaque_mark_as_text_mesh_pro_does() {
    let brightest = |text: &str| {
        let mut view = TerminalView::new(200.0, 80.0);

        view.set_text(text);

        let image = TerminalImage::draw(&view, 1.0);

        image
            .rgba
            .chunks(4)
            .map(|pixel| pixel[..3].iter().copied().min().unwrap_or(0))
            .max()
            .unwrap_or(0)
    };

    // Text Mesh Pro draws a mark over its text: an opaque one leaves only its own grey, 0x55, and a half transparent
    // one shows the white digit at about 0xaa.
    assert_eq!(
        brightest("<size=40><color=#ffffff><mark=#555555ff>1</mark>"),
        0x55
    );
    assert!(brightest("<size=40><color=#ffffff><mark=#55555580>1</mark>") > 0x90);
}
