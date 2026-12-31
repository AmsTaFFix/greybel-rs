use greyhack_behaviour::collect_acks;

use crate::Crypto;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AckCount {
    pub packets: i32,
    pub acks: i32,
}

impl Crypto {
    pub fn collect_acks(&self, power: i32, max_acks: i32) -> AckCount {
        let (packets, acks) = collect_acks(&mut self.world.world_mut().rng, power, max_acks);

        AckCount { packets, acks }
    }
}
