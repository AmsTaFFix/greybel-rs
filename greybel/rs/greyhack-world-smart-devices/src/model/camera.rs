use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CameraFeed {
    pub local_ip: String,
    pub npcs: Vec<CameraNpc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CameraNpc {
    pub name: String,
    pub online: bool,
}

impl CameraFeed {
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a camera feed serializes")
    }
}
