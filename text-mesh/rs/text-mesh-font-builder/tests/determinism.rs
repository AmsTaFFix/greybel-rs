use crate::support::determinism::Output;
use crate::support::read_recordings;

#[test]
fn should_build_identical_output_twice() {
    let fonts: Vec<_> = read_recordings()
        .into_iter()
        .filter(|recording| {
            ["FiraMono-Regular SDF", "Sarabun-Regular SDF"].contains(&recording.name.as_str())
        })
        .collect();

    let outputs: Vec<(Output, Output)> = fonts
        .iter()
        .map(|recording| {
            (
                Output::from_font(&recording.build()),
                Output::from_font(&recording.build()),
            )
        })
        .collect();

    assert_eq!(outputs.len(), 2);
    for (first, second) in outputs {
        assert!(!first.pngs.is_empty());
        assert_eq!(first.source, second.source);
        assert_eq!(first.pngs, second.pngs);
    }
}
