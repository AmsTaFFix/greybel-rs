use crate::support::comparison::{BuiltRecording, build_recordings};
use crate::support::unity::{KNOWN_DIFFERENCES, KnownDifference};

#[test]
fn should_build_every_recorded_font() {
    let expected = 3;

    let recordings = build_recordings();

    assert_eq!(recordings.len(), expected);
    for known in KNOWN_DIFFERENCES {
        assert!(
            recordings.iter().any(|font| font.name() == known.font),
            "{}: no such recording",
            known.font
        );
    }
}

#[test]
fn should_compute_unitys_face_info() {
    let recordings = build_recordings();

    let differences: Vec<_> = recordings
        .iter()
        .map(|font| (font.name(), font.face_differences()))
        .filter(|(_, differences)| !differences.is_empty())
        .collect();

    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn should_include_unitys_characters() {
    let recordings = build_recordings();

    let differences: Vec<_> = recordings
        .iter()
        .map(|font| {
            (
                font.name(),
                font.character_differences(),
                font.font.unmapped_characters.clone(),
            )
        })
        .filter(|(_, differences, _)| !differences.is_empty())
        .collect();

    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn should_compute_unitys_glyph_metrics_exactly() {
    let recordings = build_recordings();

    let differences: Vec<_> = recordings
        .iter()
        .map(|font| (font.name(), font.metric_difference()))
        .filter(|(_, difference)| difference.glyphs > 0)
        .collect();

    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn should_place_every_glyph_where_unity_does() {
    let recordings = build_recordings();

    let differences: Vec<_> = recordings
        .iter()
        .map(|font| {
            (
                font.name(),
                font.rect_differences(),
                font.font.atlases.len(),
                font.images.len(),
            )
        })
        .filter(|(_, rects, ours, theirs)| !rects.is_empty() || ours != theirs)
        .collect();

    assert!(differences.is_empty(), "{differences:?}");
}

#[test]
fn should_render_unitys_atlases_within_the_known_differences() {
    let recordings = build_recordings();

    let measurements: Vec<(&BuiltRecording, _, _)> = recordings
        .iter()
        .map(|font| (font, font.pixel_difference(), font.atlas_difference()))
        .collect();

    for (font, difference, atlas) in measurements {
        println!("{}", font.report());

        match KnownDifference::find(font.name(), "atlas pixels") {
            Some(known) => {
                assert!(
                    difference.mean <= known.mean
                        && difference.max <= known.max
                        && atlas.max <= known.max,
                    "{}: atlas pixels differ by mean {:.4} max {} (known: {} / {}; {})",
                    font.name(),
                    difference.mean,
                    difference.max,
                    known.mean,
                    known.max,
                    known.reason
                );
                assert!(
                    difference.max > 0,
                    "{}: atlas pixels no longer differ; drop the known difference",
                    font.name()
                );
            }
            None => assert_eq!((difference.max, atlas.max), (0, 0), "{}", font.name()),
        }
    }
}
