use duplex_core::{Peer, Protocol};

use crate::protocol::server::{RelayChannel, Server, StartFailure, StartTask};
use crate::protocol::supervisor::Supervisor;

pub(in crate::daemon) struct RelayRequest<'a>(pub &'a StartTask<'a>);

impl RelayRequest<'_> {
    pub(in crate::daemon) fn has_valid_channels(relays: &[RelayChannel]) -> bool {
        let own_channels = [
            <<Server as Peer>::Protocol as Protocol>::CHANNEL_ID,
            <<Supervisor as Peer>::Protocol as Protocol>::CHANNEL_ID,
        ];
        let mut channels: Vec<u32> = relays.iter().map(|relay| relay.channel).collect();

        channels.sort_unstable();
        channels.dedup();

        channels.len() == relays.len()
            && !channels
                .iter()
                .any(|channel| own_channels.contains(channel))
    }

    pub(in crate::daemon) fn check(&self) -> Result<(), StartFailure> {
        let message = self.0;

        if !Self::has_valid_channels(&message.relays) {
            return Err(StartFailure::InvalidChannel);
        }

        Ok(())
    }
}
