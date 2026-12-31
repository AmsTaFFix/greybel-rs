use serde_json::Value as Json;
use support::replay;

use crate::support;

#[test]
fn should_enumerate_like_the_game() {
    let fixtures: Json =
        serde_json::from_str(include_str!("fixtures/dictionary.json")).expect("fixtures");
    let series = fixtures["series"].as_array().expect("series");
    let steps = replay(series);

    for recorded_step in &steps {
        let (series_index, step, change) = (
            recorded_step.series_index,
            recorded_step.step,
            &recorded_step.change,
        );

        assert!(
            recorded_step.matches_game,
            "series {series_index} step {step}: {change:?}"
        );
        assert_eq!(
            recorded_step.actual_entries, recorded_step.expected_entries,
            "series {series_index} step {step}: {change:?}"
        );
        assert_eq!(recorded_step.len, recorded_step.expected_entries.len());
        for (position, entry) in recorded_step.expected_entries.iter().enumerate() {
            assert_eq!(recorded_step.indexed_entries[position], Some(*entry));
        }

        assert_eq!(recorded_step.end_entry, None);
    }

    assert_eq!(steps.len(), 16 * 150);
}
