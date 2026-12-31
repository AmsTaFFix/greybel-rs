use super::LanPort;
use crate::{DeviceKind, FirewallRule};

#[derive(Debug, Clone, PartialEq)]
pub struct LanNode<K> {
    pub key: K,
    pub kind: DeviceKind,
    /// Empty for hubs, which have no address.
    pub local_ip: String,
    /// Ignored for devices.
    pub gateway: String,
    pub hidden: bool,
    pub firewall: Vec<FirewallRule>,
    /// Preserves the order of local ports and forwards.
    pub ports: Vec<LanPort>,
}

impl<K> LanNode<K> {
    #[must_use]
    pub fn new(key: K, kind: DeviceKind, local_ip: &str) -> Self {
        Self {
            key,
            kind,
            local_ip: local_ip.to_owned(),
            gateway: String::new(),
            hidden: false,
            firewall: Vec::new(),
            ports: Vec::new(),
        }
    }

    #[must_use]
    pub const fn is_device(&self) -> bool {
        is_device(self.kind)
    }
}

#[must_use]
pub const fn is_device(kind: DeviceKind) -> bool {
    matches!(
        kind,
        DeviceKind::Router | DeviceKind::Switch | DeviceKind::Hub
    )
}

pub(super) const fn rank(kind: DeviceKind) -> u8 {
    match kind {
        DeviceKind::Router => 2,
        DeviceKind::Switch | DeviceKind::Hub => 1,
        _ => 0,
    }
}
