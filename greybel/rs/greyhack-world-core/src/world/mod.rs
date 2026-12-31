mod events;
mod persistent_state;
mod reference;

pub use events::{ClockAdvance, ClockAdvanceEnd, RebootEvent};
use greyhack_behaviour::{Rng, WORLD_SECRET_LENGTH, WorldSeed};
use greyhack_world_effects::{EventQueue, WorkQueue};
use greyhack_world_programs::StateMap;
pub use persistent_state::PersistentState;
pub use reference::WorldRef;

use crate::{ComputerId, PersonId};

/// Never carry a borrow across an await or another service call.
#[derive(Debug)]
pub struct World {
    pub seed: u64,
    /// Saved with `world_meta`.
    pub rng: Rng,
    /// [`ComputerId`] 0 after a game over.
    pub player: ComputerId,
    pub player_person: PersonId,
    pub time_seconds: u64,
    /// In `1 / rate` tick-second units; always below the tick rate.
    pub clock_carry: u32,
    /// Derived from the seed, or copied from Grey Hack for mirrored worlds.
    pub world_seed: WorldSeed,
    pub events: std::rc::Rc<EventQueue>,
    pub works: std::rc::Rc<WorkQueue>,
    pub process_ends: std::collections::BTreeSet<ComputerId>,
    /// Owned by the domains above core.
    states: StateMap,
}

impl World {
    #[must_use]
    pub fn new(seed: u64, player: ComputerId, time_seconds: u64) -> Self {
        let events = std::rc::Rc::new(EventQueue::default());
        let works = std::rc::Rc::new(WorkQueue::new(events.clone()));

        Self {
            seed,
            rng: Rng::new(seed),
            player,
            player_person: PersonId(0),
            time_seconds,
            clock_carry: 0,
            world_seed: WorldSeed::new(generate_secret(seed)),
            events,
            works,
            process_ends: std::collections::BTreeSet::new(),
            states: StateMap::default(),
        }
    }

    pub fn attach_queues(
        &mut self,
        events: std::rc::Rc<EventQueue>,
        works: std::rc::Rc<WorkQueue>,
    ) {
        self.events = events;
        self.works = works;
    }

    pub fn take_changed_computers(&mut self) -> Vec<ComputerId> {
        std::mem::take(&mut self.process_ends).into_iter().collect()
    }

    /// Creates the default on first access.
    pub fn state<T: Default + Send + 'static>(&mut self) -> &T {
        self.states.state::<T>()
    }

    /// Creates the default on first access.
    pub fn state_mut<T: Default + Send + 'static>(&mut self) -> &mut T {
        self.states.state_mut::<T>()
    }

    #[must_use]
    pub fn state_ref<T: Send + 'static>(&self) -> Option<&T> {
        self.states.get::<T>()
    }

    #[must_use]
    pub fn has_player(&self) -> bool {
        self.player != ComputerId(0)
    }

    #[must_use]
    pub fn is_player(&self, computer: ComputerId) -> bool {
        self.player == computer
    }

    #[must_use]
    pub fn world_seed(&self) -> &WorldSeed {
        &self.world_seed
    }

    /// Existing license plates retain their original secret.
    pub fn set_world_secret(&mut self, secret: Vec<u8>) {
        self.world_seed = WorldSeed::new(secret);
    }
}

/// Matches Grey Hack's draw count.
fn generate_secret(seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed ^ SECRET_SALT);

    (0..WORLD_SECRET_LENGTH)
        .map(|_| {
            u8::try_from(rng.draw_in_range(0, 255)).expect("value fits the target integer type")
        })
        .collect()
}

/// Separates secret generation from the world random sequence.
const SECRET_SALT: u64 = 0x5745_524c_4453_4543;

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
