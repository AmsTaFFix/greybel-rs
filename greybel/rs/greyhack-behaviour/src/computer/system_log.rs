use serde::{Deserialize, Serialize};

use crate::{hash_password, is_reserved_ip, is_valid_ip};

pub const SYSTEM_LOG_PATH: &str = "/var/system.log";

pub const SYSTEM_LOG_FOLDER: &str = "/var";

pub const SYSTEM_LOG_NAME: &str = "system.log";

pub const SYSTEM_LOG_PERMISSIONS: &str = "-rwxr-xr-x";

pub const SYSTEM_LOG_FOLDER_PERMISSIONS: &str = "drwxr-xr-x";

/// The game uses the MD5 of the player's Steam ID; this world derives it from the seed.
#[must_use]
pub fn derive_player_net_id(seed: u64) -> String {
    hash_password(&format!("player:{seed}"))
}

/// The game draws a GUID per player; here it is derived from the seed.
#[must_use]
pub fn derive_token_trace(seed: u64, generation: u32) -> String {
    let digest = if generation == 0 {
        hash_password(&format!("token-trace:{seed}"))
    } else {
        hash_password(&format!("token-trace:{seed}:{generation}"))
    };

    format!(
        "{}-{}-{}-{}-{}",
        &digest[0..8],
        &digest[8..12],
        &digest[12..16],
        &digest[16..20],
        &digest[20..32]
    )
}

pub const MAX_LOG_ENTRIES: usize = 275;

define_enum! {
    #[derive(Serialize, Deserialize)]
    #[serde(into = "i64", try_from = "i64")]
    pub enum LogAction {
        Open = 0,
        Close = 1,
        Shell = 2,
        Remove = 3,
        Bounce = 4,
        Download = 5,
        Upload = 6,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub action: LogAction,
    pub ip: String,
    /// Game date in `dd/MMM/yyyy - HH:mm` format.
    pub fecha: String,
    pub puerto: i64,
    pub file: String,
    #[serde(rename = "bounceIp")]
    pub bounce_ip: String,
    #[serde(rename = "playerNetID")]
    pub player_net_id: String,
    pub tutorial: bool,
    #[serde(rename = "tokenTrace", default)]
    pub token_trace: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemLog {
    #[serde(rename = "contentLog")]
    pub content_log: Vec<LogEntry>,
}

impl SystemLog {
    #[must_use]
    pub fn parse(content: &str) -> Option<Self> {
        if content.is_empty() {
            return Some(Self::default());
        }

        serde_json::from_str(content).ok()
    }

    pub fn add(&mut self, entry: LogEntry) {
        self.content_log.push(entry);

        if self.content_log.len() > MAX_LOG_ENTRIES {
            let excess = self.content_log.len() - MAX_LOG_ENTRIES;

            self.content_log.drain(..excess);
        }
    }

    #[must_use]
    pub fn find_initial_bounce(
        &self,
        bounced_ip: &str,
        player_net_id: &str,
        token_trace: &str,
    ) -> Option<&LogEntry> {
        self.content_log.iter().find(|entry| {
            entry.token_trace == token_trace
                && entry.bounce_ip == bounced_ip
                && entry.player_net_id == player_net_id
        })
    }

    #[must_use]
    pub fn find_traceable_bounce(
        &self,
        bounced_ip: &str,
        player_net_id: &str,
        token_trace: &str,
    ) -> Option<&LogEntry> {
        self.find_initial_bounce(bounced_ip, player_net_id, token_trace)
            .filter(|entry| is_valid_ip(&entry.ip) && !is_reserved_ip(&entry.ip))
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a log is serializable")
    }
}
