use mono_random::Random;

use crate::support::dotnet::DOTNET_SAMPLES;

#[test]
fn should_match_dotnet_next_double_sequences() {
    let cases = DOTNET_SAMPLES;
    let outcomes: Vec<(i32, Vec<f64>)> = cases
        .iter()
        .map(|&(seed, _, _)| {
            let mut generator = Random::new(seed);

            (seed, (0..4).map(|_| generator.next_double()).collect())
        })
        .collect();

    for ((seed, actual_values), &(_, doubles, _)) in outcomes.iter().zip(cases) {
        assert_eq!(*actual_values, doubles, "NextDouble, seed {seed}");
    }
}

#[test]
fn should_match_dotnet_next_below_sequences() {
    let cases = DOTNET_SAMPLES;
    let outcomes: Vec<(i32, Vec<usize>)> = cases
        .iter()
        .map(|&(seed, _, _)| {
            let mut generator = Random::new(seed);

            (seed, (0..4).map(|_| generator.next_below(100)).collect())
        })
        .collect();

    for ((seed, actual_values), &(_, _, expected_values)) in outcomes.iter().zip(cases) {
        assert_eq!(*actual_values, expected_values, "Next(100), seed {seed}");
    }
}
