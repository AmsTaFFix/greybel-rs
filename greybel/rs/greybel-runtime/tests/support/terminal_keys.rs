use std::cell::{Cell, OnceCell};

use duplex_scheduler::Clock as _;
use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::provider::PollKey;

use super::Harness;

const REPEAT_DELAY: u64 = 400;
const REPEAT_INTERVAL: usize = 40;

pub struct TerminalKeySource;

impl TerminalKeySource {
    /// Milliseconds; exceeds the repeat delay and snapshot delivery, preventing a gap before the first repeat.
    pub const RELEASE_DELAY: u32 = 750;

    /// Times are milliseconds after the first poll.
    pub fn create_characters(key: Key, start: u64, end: u64) -> Vec<(u64, Key)> {
        std::iter::once(start)
            .chain((start + REPEAT_DELAY..=end).step_by(REPEAT_INTERVAL))
            .map(|time| (time, key))
            .collect()
    }

    pub fn serve(harness: &Harness, characters: Vec<(u64, Key)>) {
        let clock = harness.scheduler();
        let start = OnceCell::new();
        let previous_time = Cell::new(None);

        harness.page().handle(move |_: PollKey, response, _next| {
            let start = *start.get_or_init(|| clock.now());
            let time = u64::try_from(clock.now().saturating_sub(start).as_millis()).unwrap();
            let presses: Vec<Key> = characters
                .iter()
                .filter(|(character_time, _)| {
                    *character_time <= time
                        && previous_time
                            .get()
                            .is_none_or(|previous| *character_time > previous)
                })
                .map(|(_, key)| *key)
                .collect();

            previous_time.set(Some(time));
            response.respond(KeyPollResult {
                key: presses.last().copied(),
                presses: Some(presses),
                active_keys: None,
            });
        });
    }
}
