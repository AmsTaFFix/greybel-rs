use serde::{Deserialize, Deserializer};

pub(super) struct SessionId;

impl SessionId {
    const ERROR: &'static str = "session ids are numbers; use an integer such as `\"session\": 1`, not `\"session\": \"1\"`";

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<u32, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;

        Self::parse(&value).map_err(serde::de::Error::custom)
    }

    pub(super) fn deserialize_optional<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;

        if value.is_null() {
            Ok(None)
        } else {
            Self::parse(&value)
                .map(Some)
                .map_err(serde::de::Error::custom)
        }
    }

    fn parse(value: &serde_json::Value) -> Result<u32, &'static str> {
        value
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(Self::ERROR)
    }
}
