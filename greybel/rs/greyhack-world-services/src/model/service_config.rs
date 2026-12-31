use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub const DEFAULT_ENCODE_PATH: &str = "/server/encode.src";
pub const DEFAULT_DECODE_PATH: &str = "/server/decode.bin";
pub const DEFAULT_REPOSITORY_PATH: &str = "/server/aptfiles";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SshdConfig {
    pub encryption_enabled: bool,
    pub message_encrypted_conn: bool,
    pub path_enc: String,
    pub path_dec: String,
}

impl Default for SshdConfig {
    fn default() -> Self {
        Self {
            encryption_enabled: false,
            message_encrypted_conn: true,
            path_enc: DEFAULT_ENCODE_PATH.to_owned(),
            path_dec: DEFAULT_DECODE_PATH.to_owned(),
        }
    }
}

impl SshdConfig {
    #[must_use]
    pub fn parse(content: &str) -> Option<Self> {
        let config: Self = serde_json::from_str(content).ok()?;

        config.encryption_enabled.then_some(config)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HttpConfig {
    #[serde(rename = "softwareDescription")]
    pub software: IndexMap<String, SoftwareInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SoftwareInfo {
    pub description: String,
    pub price: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepositoryConfig {
    pub path_repo: String,
    pub repo_sources: IndexMap<String, String>,
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            path_repo: DEFAULT_REPOSITORY_PATH.to_owned(),
            repo_sources: IndexMap::new(),
        }
    }
}

pub(crate) fn serialize_config(config: &impl Serialize) -> String {
    serde_json::to_string_pretty(config).expect("a service configuration serializes")
}
