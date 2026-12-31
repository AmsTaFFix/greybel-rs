use std::fmt;
use std::time::Duration;

use duplex_core::ErrorCode;

use super::{Client, ClientError, ClientOptions, Subscription};
use crate::protocol::PLUGIN_VERSION;
use crate::protocol::greyhack::{GreybelNotification, StatusRpc};

#[derive(Debug, thiserror::Error)]
pub struct HookUnreachable {
    pub port: u16,
    #[source]
    pub source: ClientError,
}

impl HookUnreachable {
    #[must_use]
    pub fn is_version_refusal(&self) -> bool {
        matches!(
            self.source,
            ClientError::Refusal(ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion)
        )
    }
}

impl fmt::Display for HookUnreachable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let port = self.port;

        if self.is_version_refusal() {
            write!(
                formatter,
                "Grey Hack's message hook on port {port} is incompatible with this version of Greybel; \
                 `greybel game hook install` updates it."
            )
        } else {
            write!(
                formatter,
                "Grey Hack's message hook doesn't respond on port {port}: {}",
                self.source
            )
        }
    }
}

#[derive(Debug)]
pub struct HookConnection {
    port: u16,
    client: Client,
    status: StatusRpc<'static>,
    /// Opened before the first health check, so the hook's statuses and session changes arrive in the order it sent
    /// them.
    statuses: Subscription,
}

impl HookConnection {
    const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

    pub async fn probe(port: u16) -> Result<Self, HookUnreachable> {
        Self::open(ClientOptions {
            connect_attempts: 1,
            request_timeout: Self::PROBE_TIMEOUT,
            ..ClientOptions::with_port(port)
        })
        .await
    }

    /// A failed health check closes the connection.
    pub async fn open(options: ClientOptions) -> Result<Self, HookUnreachable> {
        let port = options.port;
        let client = Client::connect(options)
            .await
            .map_err(|source| HookUnreachable { port, source })?;
        let statuses = client.subscribe(|notification| {
            matches!(
                notification,
                GreybelNotification::StatusRpc(_) | GreybelNotification::SessionChangeRpc(_)
            )
        });
        let status = Self::check_health(&client, port).await?;

        Ok(Self {
            port,
            client,
            status,
            statuses,
        })
    }

    /// Returns the next `SessionChangeRpc` or any client's `StatusRpc`; a closed connection fails.
    pub async fn receive_status(&mut self) -> Result<&StatusRpc<'static>, HookUnreachable> {
        loop {
            match self.statuses.receive().await {
                Some(GreybelNotification::StatusRpc(status)) => self.status = status,
                Some(GreybelNotification::SessionChangeRpc(change)) => {
                    self.status = StatusRpc {
                        status: self.status.status,
                        has_player_client: change.has_player_client,
                        is_single_player: change.is_single_player,
                        plugin_version: change.plugin_version,
                        game_version: change.game_version,
                    };
                }
                Some(_) => continue,
                None => {
                    return Err(HookUnreachable {
                        port: self.port,
                        source: ClientError::Disconnect,
                    });
                }
            }

            return Ok(&self.status);
        }
    }

    /// A failed health check closes the connection.
    pub async fn check(&mut self) -> Result<(), HookUnreachable> {
        self.status = Self::check_health(&self.client, self.port).await?;

        Ok(())
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn client(&self) -> &Client {
        &self.client
    }

    #[must_use]
    pub fn status(&self) -> &StatusRpc<'static> {
        &self.status
    }

    #[must_use]
    pub fn version_mismatch(&self) -> Option<&str> {
        Some(self.status.plugin_version.as_ref()).filter(|version| *version != PLUGIN_VERSION)
    }

    pub async fn shutdown(&self) {
        self.client.shutdown().await;
    }

    async fn check_health(
        client: &Client,
        port: u16,
    ) -> Result<StatusRpc<'static>, HookUnreachable> {
        match client.health_check().await {
            Ok(status) => Ok(status),
            Err(source) => {
                client.shutdown().await;

                Err(HookUnreachable { port, source })
            }
        }
    }
}
