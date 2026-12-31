use std::time::Duration;

use crate::api::OriginPolicy;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: Option<String>,
    pub max_connections: u32,
    pub allowed_origins: OriginPolicy,
    pub saves_per_minute: u32,
    pub save_window: Duration,
    pub client_ip_header: Option<String>,
    pub log_format: LogFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

#[derive(Debug, thiserror::Error)]
#[error("{name} has an invalid value: {value}")]
pub struct ConfigError {
    name: &'static str,
    value: String,
}

impl Config {
    const DEFAULT_CLIENT_IP_HEADER: &str = "do-connecting-ip";
    const DEFAULT_ORIGIN: &str = crate::endpoints::EDITOR_SITE;

    pub fn from_env() -> Result<Self, ConfigError> {
        Self::read(|name| std::env::var(name).ok())
    }

    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let client_ip_header =
            get("CLIENT_IP_HEADER").unwrap_or_else(|| Self::DEFAULT_CLIENT_IP_HEADER.to_owned());

        Ok(Self {
            port: Self::parse_number(&get, "PORT", 8080)?,
            database_url: get("DATABASE_URL").filter(|url| !url.is_empty()),
            max_connections: Self::parse_number(&get, "DATABASE_MAX_CONNECTIONS", 5)?,
            allowed_origins: OriginPolicy::parse(
                &get("ALLOWED_ORIGINS").unwrap_or_else(|| Self::DEFAULT_ORIGIN.to_owned()),
            ),
            saves_per_minute: Self::parse_number(&get, "SAVES_PER_MINUTE", 30)?,
            save_window: Duration::from_secs(60),
            client_ip_header: (!client_ip_header.is_empty()).then_some(client_ip_header),
            log_format: match get("LOG_FORMAT").as_deref().map(str::trim) {
                None | Some("" | "text") => LogFormat::Text,
                Some("json") => LogFormat::Json,
                Some(value) => {
                    return Err(ConfigError {
                        name: "LOG_FORMAT",
                        value: value.to_owned(),
                    });
                }
            },
        })
    }

    fn parse_number<N: std::str::FromStr>(
        get: &impl Fn(&str) -> Option<String>,
        name: &'static str,
        default: N,
    ) -> Result<N, ConfigError> {
        match get(name) {
            Some(value) => value
                .trim()
                .parse()
                .map_err(|_| ConfigError { name, value }),
            None => Ok(default),
        }
    }
}
