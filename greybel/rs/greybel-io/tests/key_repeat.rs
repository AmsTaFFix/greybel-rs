use std::time::Duration;

use greybel_io::{Key, KeyRepeat};

use crate::support::key_repeat::{
    create_characters, sample, sample_every, sample_repeat_keys, sample_with_release_delay,
};

/// `poll_input` reads keys at most every 250 ms; VS Code's runs read them about every 255 to 260.
const POLL_INPUT_INTERVAL: u64 = 260;

#[test]
fn should_keep_a_key_down_active_through_the_repeat_delay_until_its_repeats_end() {
    let d = Key::Char('d');

    assert_eq!(
        sample(
            &create_characters(d, 0, 2_000),
            &[0, 380, 600, 2_000, 2_240, 2_260]
        ),
        [vec![d], vec![d], vec![d], vec![d], vec![d], vec![]]
    );
}

#[test]
fn should_release_a_tapped_key_after_the_release_delay() {
    let d = Key::Char('d');

    assert_eq!(
        sample_with_release_delay(120, &[(0, d)], &[0, 100, 120]),
        [vec![d], vec![d], vec![]]
    );
}

#[test]
fn should_release_a_tapped_key_after_300_ms_by_default() {
    let d = Key::Char('d');
    let mut key_repeat = KeyRepeat::default();

    key_repeat.record_presses(&[d], Duration::ZERO);

    assert_eq!(
        (
            key_repeat.active_keys(Duration::from_millis(299)),
            key_repeat.active_keys(Duration::from_millis(300))
        ),
        (vec![d], vec![])
    );
}

#[test]
fn should_keep_a_key_active_at_the_repeat_rate_after_a_release_delay_below_the_repeat_delay() {
    let d = Key::Char('d');

    assert_eq!(
        sample_with_release_delay(
            150,
            &create_characters(d, 0, 2_000),
            &[100, 160, 400, 1_000, 2_000, 2_240, 2_260]
        ),
        [vec![d], vec![], vec![d], vec![d], vec![d], vec![d], vec![]]
    );
}

#[test]
fn should_keep_a_repeating_key_active_while_another_key_is_tapped() {
    let right = Key::Right;
    let space = Key::Char(' ');
    let mut characters = create_characters(right, 0, 1_000);

    characters.push((1_010, space));

    assert_eq!(
        sample(&characters, &[1_000, 1_020, 1_300, 1_500, 1_520]),
        [
            vec![right],
            vec![right, space],
            vec![right, space],
            vec![right, space],
            vec![]
        ]
    );
}

#[test]
fn should_keep_a_tapped_key_active_after_another_key_is_tapped() {
    let d = Key::Char('d');
    let w = Key::Char('w');

    assert_eq!(
        sample(&[(0, d), (100, w)], &[100, 480, 500, 580, 600]),
        [vec![d, w], vec![d, w], vec![w], vec![w], vec![]]
    );
}

#[test]
fn should_keep_the_previous_key_active_after_a_change_of_direction() {
    let mut characters = create_characters(Key::Right, 0, 1_000);

    characters.extend(create_characters(Key::Left, 1_100, 2_000));

    assert_eq!(
        sample(&characters, &[1_080, 1_100, 1_580, 1_600, 2_220, 2_240]),
        [
            vec![Key::Right],
            vec![Key::Right, Key::Left],
            vec![Key::Right, Key::Left],
            vec![Key::Left],
            vec![Key::Left],
            vec![]
        ]
    );
}

#[test]
fn should_release_an_arrow_key_after_its_repeats_end() {
    assert_eq!(
        sample(
            &create_characters(Key::Left, 0, 1_000),
            &[500, 1_240, 1_260]
        ),
        [vec![Key::Left], vec![Key::Left], vec![]]
    );
}

#[test]
fn should_count_characters_of_one_poll_as_a_repeat() {
    let d = Key::Char('d');
    let mut key_repeat = KeyRepeat::default();

    key_repeat.record_presses(&[d, d], Duration::ZERO);

    assert_eq!(
        (
            key_repeat.active_keys(Duration::from_millis(240)),
            key_repeat.active_keys(Duration::from_millis(260))
        ),
        (vec![d], vec![])
    );
}

#[test]
fn should_report_no_repeat_key_for_a_tap() {
    assert_eq!(
        sample_repeat_keys(&[(0, Key::Char('d'))], &[0, 300, 480]),
        [vec![], vec![], vec![]]
    );
}

#[test]
fn should_report_a_repeat_key_from_its_first_repeat_until_its_repeats_end() {
    let d = Key::Char('d');

    assert_eq!(
        sample_repeat_keys(
            &create_characters(d, 0, 1_000),
            &[380, 400, 1_000, 1_240, 1_260]
        ),
        [vec![], vec![d], vec![d], vec![d], vec![]]
    );
}

#[test]
fn should_end_the_repeats_of_a_key_at_another_keys_press() {
    let mut characters = create_characters(Key::Right, 0, 1_000);

    characters.push((1_010, Key::Char(' ')));

    assert_eq!(
        sample_repeat_keys(&characters, &[1_000, 1_240, 1_260]),
        [vec![Key::Right], vec![Key::Right], vec![]]
    );
}

#[test]
fn should_keep_a_repeating_key_active_with_a_tap_that_arrives_in_the_next_poll() {
    let left = Key::Left;
    let space = Key::Char(' ');
    let mut characters = create_characters(left, 0, 1_040);

    characters.push((1_050, space));

    assert_eq!(
        sample_every(
            &characters,
            POLL_INPUT_INTERVAL,
            &[1_040, 1_300, 1_560, 1_820]
        ),
        [vec![left], vec![left, space], vec![left, space], vec![]]
    );
}

#[test]
fn should_take_a_press_after_a_long_pause_as_a_new_key() {
    let d = Key::Char('d');
    let space = Key::Char(' ');
    let mut key_repeat = KeyRepeat::default();

    key_repeat.record_presses(&[d, d], Duration::ZERO);
    key_repeat.record_presses(&[space, d], Duration::from_millis(2_000));

    assert_eq!(
        (
            key_repeat.active_keys(Duration::from_millis(2_000)),
            key_repeat.repeat_keys(Duration::from_millis(2_000)),
            key_repeat.active_keys(Duration::from_millis(2_300))
        ),
        (vec![space, d], vec![], vec![])
    );
}

#[test]
fn should_give_the_time_until_its_release_for_a_key_until_it_repeats() {
    let d = Key::Char('d');
    let mut key_repeat = KeyRepeat::default();

    key_repeat.record_presses(&[d], Duration::ZERO);

    let tap = key_repeat.release_delays(Duration::from_millis(100));

    key_repeat.record_presses(&[d], Duration::from_millis(250));

    assert_eq!(
        (tap, key_repeat.release_delays(Duration::from_millis(250))),
        (vec![(d, Duration::from_millis(200))], vec![])
    );
}
