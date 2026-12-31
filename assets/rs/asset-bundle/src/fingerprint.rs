use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Bundle;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    pub game: String,
    pub files: BTreeMap<String, String>,
}

impl Fingerprint {
    pub fn read(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("a fingerprint serializes");

        json.push('\n');

        json
    }
}

impl Bundle {
    #[must_use]
    pub fn compute_fingerprint(&self, game: &str) -> Fingerprint {
        let files = self
            .names()
            .map(|name| {
                let digest = Sha256::digest(self.file(name).unwrap_or_default());
                let hex = digest.iter().fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");

                    hex
                });

                (name.to_owned(), hex)
            })
            .collect();

        Fingerprint {
            game: game.to_owned(),
            files,
        }
    }
}
