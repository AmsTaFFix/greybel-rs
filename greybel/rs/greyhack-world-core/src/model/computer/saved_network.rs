use crate::{NetCardFailure, Router};

/// Snapshot at connect time; a changed router password no longer matches (`ConfigOS.SavedNetwork`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedNetwork {
    pub bssid: String,
    pub essid: String,
    pub password: String,
    pub public_ip: String,
}

impl SavedNetwork {
    #[must_use]
    pub fn from_router(router: &Router) -> Self {
        Self {
            bssid: router.bssid.clone().unwrap_or_default(),
            essid: router.essid.clone().unwrap_or_default(),
            password: router.wifi_password.clone(),
            public_ip: router.public_ip.clone(),
        }
    }
}

/// The game only shows this in the client's network window (`NetworkHelperServer.IwconfigUIServerRpc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedWifiFailure {
    NoWlan0,
    UnknownRouter,
    NonPayment,
    OutOfRange,
    IncorrectPassword,
    Connection(NetCardFailure),
}
