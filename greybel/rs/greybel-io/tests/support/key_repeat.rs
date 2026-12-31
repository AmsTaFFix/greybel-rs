use std::time::Duration;

use greybel_io::{Key, KeyRepeat};

const POLL_INTERVAL: u64 = 20;
/// Above `REPEAT_DELAY`, so a key that stays down has no gap before its first repeat.
pub const RELEASE_DELAY: u64 = 500;
const REPEAT_DELAY: u64 = 400;
const REPEAT_INTERVAL: u64 = 40;

pub fn create_characters(key: Key, start: u64, end: u64) -> Vec<(u64, Key)> {
    std::iter::once(start)
        .chain((start + REPEAT_DELAY..=end).step_by(usize::try_from(REPEAT_INTERVAL).unwrap()))
        .map(|time| (time, key))
        .collect()
}

pub fn sample(characters: &[(u64, Key)], sample_times: &[u64]) -> Vec<Vec<Key>> {
    sample_with_release_delay(RELEASE_DELAY, characters, sample_times)
}

pub fn sample_with_release_delay(
    release_delay: u64,
    characters: &[(u64, Key)],
    sample_times: &[u64],
) -> Vec<Vec<Key>> {
    sample_with(
        KeyRepeat::new(Duration::from_millis(release_delay)),
        characters,
        POLL_INTERVAL,
        sample_times,
        KeyRepeat::active_keys,
    )
}

pub fn sample_repeat_keys(characters: &[(u64, Key)], sample_times: &[u64]) -> Vec<Vec<Key>> {
    sample_with(
        create_key_repeat(),
        characters,
        POLL_INTERVAL,
        sample_times,
        KeyRepeat::repeat_keys,
    )
}

pub fn sample_every(
    characters: &[(u64, Key)],
    poll_interval: u64,
    sample_times: &[u64],
) -> Vec<Vec<Key>> {
    sample_with(
        create_key_repeat(),
        characters,
        poll_interval,
        sample_times,
        KeyRepeat::active_keys,
    )
}

fn create_key_repeat() -> KeyRepeat {
    KeyRepeat::new(Duration::from_millis(RELEASE_DELAY))
}

fn sample_with(
    mut key_repeat: KeyRepeat,
    characters: &[(u64, Key)],
    poll_interval: u64,
    sample_times: &[u64],
    read: fn(&KeyRepeat, Duration) -> Vec<Key>,
) -> Vec<Vec<Key>> {
    let mut samples = Vec::new();
    let end = sample_times.iter().copied().max().unwrap_or(0);
    let mut previous_time = None;

    for time in (0..=end).step_by(usize::try_from(poll_interval).unwrap()) {
        let presses: Vec<Key> = characters
            .iter()
            .filter(|(character_time, _)| {
                *character_time <= time
                    && previous_time.is_none_or(|previous| *character_time > previous)
            })
            .map(|(_, key)| *key)
            .collect();

        key_repeat.record_presses(&presses, Duration::from_millis(time));
        previous_time = Some(time);

        if sample_times.contains(&time) {
            samples.push(read(&key_repeat, Duration::from_millis(time)));
        }
    }

    samples
}
