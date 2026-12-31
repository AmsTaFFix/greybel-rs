use greyhack_behaviour::calculate_required_acks;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiCapture {
    pub power: i32,
    #[serde(rename = "numAcks")]
    pub num_acks: i32,
    pub bssid: String,
    pub essid: String,
    #[serde(rename = "origPublicIp")]
    pub public_ip: String,
}

impl WifiCapture {
    #[must_use]
    pub fn parse(content: &str) -> Option<Self> {
        serde_json::from_str(content).ok()
    }

    #[must_use]
    pub fn to_content(&self) -> String {
        serde_json::to_string(self).expect("a capture serializes")
    }

    #[must_use]
    pub const fn has_required_acks(&self) -> bool {
        self.num_acks >= calculate_required_acks(self.power)
    }
}
