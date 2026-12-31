#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnifferPacket {
    pub source: String,
    pub destination: String,
    pub protocol: String,
    pub user: String,
    pub password: String,
    pub has_encryption: bool,
    pub encoder: Option<String>,
}
