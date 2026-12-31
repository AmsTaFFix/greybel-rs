use crate::model::{ComputerDraft, ComputerId, NetworkId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouterId(pub u32);

impl RouterId {
    #[must_use]
    pub const fn computer(self) -> ComputerId {
        ComputerId(self.0)
    }

    /// Callers must ensure the computer is a router.
    #[must_use]
    pub const fn from_computer(computer: ComputerId) -> Self {
        Self(computer.0)
    }
}

use greyhack_behaviour::{DeviceKind, FirewallRule, NetworkKind, calculate_wifi_power};

/// Returned by `whois`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub name: String,
    pub mail: String,
    pub phone: String,
}

/// LAN routers and switches share the main router's public address (`LanRouter`).
#[derive(Debug, Clone, PartialEq)]
pub struct Router {
    pub id: RouterId,
    pub network: NetworkId,
    pub kind: DeviceKind,
    /// Self-referential for the main router.
    pub main: RouterId,
    pub public_ip: String,
    pub local_ip: String,
    /// Resolved by `nslookup` to the public address.
    pub domain: String,
    pub contact: Option<Contact>,
    /// `None` for LAN routers without Wi-Fi (`NetworkLan.RouterNet.ConfigWifi`).
    pub essid: Option<String>,
    pub bssid: Option<String>,
    pub wifi_password: String,
    /// Wi-Fi range is 0.5 units (`Map.posX/posY`).
    pub map: [f32; 2],
    /// `overflow` `FirewallDisable` clears the rules and disables it.
    pub firewall_active: bool,
}

impl Router {
    #[must_use]
    pub fn wifi_power(&self) -> i32 {
        calculate_wifi_power(self.bssid.as_deref().unwrap_or_default())
    }

    #[must_use]
    pub fn is_main(&self) -> bool {
        self.main == self.id
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkDraft {
    pub kind: NetworkKind,
    pub has_plan: bool,
    pub public_ip: String,
    pub domain: String,
    pub contact: Option<Contact>,
    pub position: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouterDraft<L = crate::Library, S = ()> {
    pub essid: Option<String>,
    pub bssid: Option<String>,
    pub wifi_password: String,
    pub firewall_rules: Vec<FirewallRule>,
    pub firewall_active: bool,
    /// The file system contains `/lib/kernel_router.so`.
    pub computer: Box<ComputerDraft<L, S>>,
}
