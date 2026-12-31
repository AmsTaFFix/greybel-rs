use duplex_core::{Peer, Protocol};
use greybel_daemon_server::protocol::client::{ChannelRole, RelayChannel};

use super::builder::{Transform, TranspileMode, TranspileSettings};

pub fn create_relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
    RelayChannel {
        channel: <P::Protocol as Protocol>::CHANNEL_ID,
        program_role,
    }
}

pub fn create_transform(code: &str) -> Transform<'_> {
    Transform {
        code: code.into(),
        transpile: TranspileSettings {
            mode: TranspileMode::Default,
            obfuscation: false,
            strict_mode: false,
            variables: std::collections::BTreeMap::default(),
            name_exclusions: Vec::new(),
            syntax_exclusions: None,
            multiline_strings: None,
        },
    }
}
