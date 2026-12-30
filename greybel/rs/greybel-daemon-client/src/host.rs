//! Every daemon version implements this protocol; a different duplex core major version is incompatible.

use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::ClientChannel;
use duplex_core::ErrorCode;
use duplex_transport::Transport;
use greybel_daemon_server::protocol::admin::{
    Admin, DaemonDescription, HostCredentials, Shutdown, Update, UpdateFailure, UpdateResult,
};
use greybel_daemon_server::{DaemonAccess, NativeDriver, NativeTransport};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::acknowledgement::{Acknowledgement, OpenFailure};
use crate::token::TokenHandshake;
use crate::{ConnectFailure, DaemonToolchain, Incompatibility, RequestFailure};

pub struct DaemonHostClient {
    channel: ClientChannel<Admin, NativeDriver>,
    _transport: Transport<NativeDriver>,
    description: DaemonDescription,
}

impl DaemonHostClient {
    const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
    const UPDATE_TIMEOUT: Duration = Duration::from_secs(300);

    pub async fn connect(access: &DaemonAccess) -> Result<Self, ConnectFailure> {
        let port = access.port;

        TokenHandshake::new(access)
            .open(
                || async move {
                    TcpStream::connect(("127.0.0.1", port))
                        .await
                        .map_err(|_| ConnectFailure::from_refusal(access))
                },
                |stream, token| Self::open(access, stream, token),
            )
            .await
    }

    async fn open(
        access: &DaemonAccess,
        stream: TcpStream,
        token: String,
    ) -> Result<Self, ConnectFailure> {
        let port = access.port;
        let owner =
            NativeTransport::prepare_tcp(stream).map_err(|_| ConnectFailure::NotDaemon { port })?;
        let channel =
            duplex_client::Client::<Admin, _>::new(owner.transport(), ChannelOptions::default())
                .open(&HostCredentials { token })
                .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let transport = owner
            .start()
            .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let description =
            match timeout(Self::RESPONSE_TIMEOUT, Acknowledgement::receive(&channel)).await {
                Ok(Ok(Some(description))) => description,
                Ok(Err(failure)) if failure.code == ErrorCode::Denial => {
                    return Err(ConnectFailure::Denial {
                        port,
                        token_file: access.token_file.clone(),
                    });
                }
                Ok(Err(failure))
                    if matches!(
                        failure.code,
                        ErrorCode::ClosedChannel | ErrorCode::ConnectionLoss
                    ) =>
                {
                    return Err(ConnectFailure::from_closure(access));
                }
                Ok(Err(
                    failure @ OpenFailure {
                        code: ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion,
                        ..
                    },
                )) => {
                    return Err(ConnectFailure::Incompatible(Incompatibility {
                        port,
                        version: DaemonToolchain::find(access).map(|toolchain| toolchain.version),
                        failure,
                        is_update_automatic: false,
                    }));
                }
                Err(_) => return Err(ConnectFailure::from_timeout(access)),
                _ => return Err(ConnectFailure::NotDaemon { port }),
            };

        Ok(Self {
            channel,
            _transport: transport,
            description,
        })
    }

    /// False when the daemon is absent, such as when a killed daemon's token file remains.
    pub async fn stop(access: &DaemonAccess) -> Result<bool, ConnectFailure> {
        match Self::connect(access).await {
            Ok(host) => {
                host.shutdown().await;

                Ok(true)
            }
            Err(ConnectFailure::Absent { .. }) => Ok(false),
            Err(ConnectFailure::Incompatible(incompatibility)) => {
                let Some(toolchain) = DaemonToolchain::find(access) else {
                    return Err(ConnectFailure::Incompatible(incompatibility));
                };

                toolchain
                    .stop(access)
                    .await
                    .map(|()| true)
                    .map_err(|error| ConnectFailure::Stop {
                        port: access.port,
                        error,
                    })
            }
            Err(failure) => Err(failure),
        }
    }

    #[must_use]
    pub const fn description(&self) -> &DaemonDescription {
        &self.description
    }

    pub async fn update(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
        force: bool,
    ) -> Result<UpdateResult, RequestFailure<UpdateFailure>> {
        let request = self
            .channel
            .send(&Update {
                version: version.map(Into::into),
                requirement: requirement.map(Into::into),
                force,
            })
            .map_err(|_| RequestFailure::Connection)?;

        match timeout(Self::UPDATE_TIMEOUT, request).await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(duplex_transport::Error::Failure(failure))) => {
                Err(RequestFailure::Refusal(failure))
            }
            _ => Err(RequestFailure::Connection),
        }
    }

    pub async fn shutdown(&self) {
        if self.channel.send(&Shutdown {}).is_ok() {
            self.channel.close_event().await;
        }
    }
}
