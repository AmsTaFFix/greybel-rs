#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RumorMission {
    pub public_ip: String,
    pub lan_ip: String,
    pub sender: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RumorRequest {
    Rumor(RumorMission),
    Failure(String),
}
