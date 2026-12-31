use std::time::Duration;

use crate::schema::Key;

/// The keys down at a terminal that sends characters and no key-ups, derived from the keyboard's repeat: a key that
/// stays down sends its character, again after the repeat delay, and then at the repeat rate. A key is down from its
/// first character until no character of it arrived for the release delay, or for `REPEAT_WINDOW` once it repeated;
/// a release delay below the keyboard's repeat delay releases a key until its first repeat arrives. The keyboard
/// repeats only the key pressed last, so a key that repeated before another key's press stays down until the release
/// delay after that press. Only the characters count for `poll_input`: a key is down for it while its repeats arrive,
/// so a tap is read once.
#[derive(Debug)]
pub struct KeyRepeat {
    keys: Vec<ActiveKey>,
    previous_time: Duration,
    release_delay: Duration,
}

#[derive(Debug)]
struct ActiveKey {
    key: Key,
    last_time: Duration,
    has_repeat: bool,
    /// The earliest release, set by another key's press.
    carry_time: Duration,
}

impl ActiveKey {
    fn release_time(&self, release_delay: Duration) -> Duration {
        let window = if self.has_repeat {
            KeyRepeat::REPEAT_WINDOW
        } else {
            release_delay
        };

        (self.last_time + window).max(self.carry_time)
    }
}

impl Default for KeyRepeat {
    fn default() -> Self {
        Self::new(Self::DEFAULT_RELEASE_DELAY)
    }
}

impl KeyRepeat {
    pub const DEFAULT_RELEASE_DELAY: Duration = Duration::from_millis(300);
    /// `poll_input` reads keys at most every 250 ms, so a call's presses arrived up to that long before it: a key that
    /// was still down then continues with them.
    pub const POLL_INTERVAL: Duration = Duration::from_millis(250);
    /// Longer than the usual repeat intervals, 30 to 90 milliseconds, with room for the terminal's delivery delays.
    pub const REPEAT_WINDOW: Duration = Duration::from_millis(250);

    #[must_use]
    pub const fn new(release_delay: Duration) -> Self {
        Self {
            keys: Vec::new(),
            previous_time: Duration::ZERO,
            release_delay,
        }
    }

    /// `presses` is in arrival order.
    pub fn record_presses(&mut self, presses: &[Key], time: Duration) {
        let arrival_time = self
            .previous_time
            .max(time.saturating_sub(Self::POLL_INTERVAL));
        let release_delay = self.release_delay;

        self.keys
            .retain(|active| active.release_time(release_delay) > arrival_time);
        self.previous_time = time;

        for &key in presses {
            if let Some(active) = self.keys.iter_mut().find(|active| active.key == key) {
                active.last_time = time;
                active.has_repeat = true;

                continue;
            }

            for active in self.keys.iter_mut().filter(|active| active.has_repeat) {
                active.carry_time = active.carry_time.max(time + release_delay);
            }

            self.keys.push(ActiveKey {
                key,
                last_time: time,
                has_repeat: false,
                carry_time: Duration::ZERO,
            });
        }
    }

    /// Oldest press first.
    #[must_use]
    pub fn active_keys(&self, time: Duration) -> Vec<Key> {
        self.keys
            .iter()
            .filter(|active| active.release_time(self.release_delay) > time)
            .map(|active| active.key)
            .collect()
    }

    /// Keys without a repeat, oldest press first. A repeated key is absent because its release uses `REPEAT_WINDOW`.
    #[must_use]
    pub fn release_delays(&self, time: Duration) -> Vec<(Key, Duration)> {
        self.keys
            .iter()
            .filter(|active| !active.has_repeat)
            .filter_map(|active| {
                let delay = active
                    .release_time(self.release_delay)
                    .checked_sub(time)
                    .filter(|delay| !delay.is_zero())?;

                Some((active.key, delay))
            })
            .collect()
    }

    /// Oldest press first.
    #[must_use]
    pub fn repeat_keys(&self, time: Duration) -> Vec<Key> {
        self.keys
            .iter()
            .filter(|active| active.has_repeat && active.last_time + Self::REPEAT_WINDOW > time)
            .map(|active| active.key)
            .collect()
    }
}
