mod connection;
mod context;
mod deployment;
mod error;
mod hook_connection;
mod hub;
mod id;
mod options;
mod subscription;

use std::sync::Arc;
use std::time::Duration;

use connection::Connection;
pub use context::{
    CaptureOptions, Context, ContextOptions, Evaluation, RuntimeState, TerminalKeyState,
};
pub use deployment::{DeployEnd, DeployEvent, Deployment};
pub use error::ClientError;
pub use hook_connection::{HookConnection, HookUnreachable};
use hub::Hub;
use id::IdGenerator;
pub use options::ClientOptions;
pub use subscription::{Filter, Subscription};
use tokio::sync::Mutex;

use crate::protocol::GreybelNotification;
use crate::protocol::greyhack::{
    Greybel, HealthCheckRpc, ProfileCapabilityRpc, ProfileSupportRpc, StatusRpc,
    TerminalImageCapabilityRpc, TerminalImageSupportRpc, TerminalSizeReportRpc, TerminalSizeRpc,
};

struct ClientState {
    hub: Arc<Hub>,
    connection: Mutex<Option<Connection>>,
    request_timeout: Duration,
    ids: IdGenerator,
}

impl Drop for ClientState {
    fn drop(&mut self) {
        self.hub.close(None);
    }
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<ClientState>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("connected", &self.is_connected())
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Hooks without a capability do not respond to its request.
    const CAPABILITY_TIMEOUT: Duration = Duration::from_secs(2);

    pub async fn connect(options: ClientOptions) -> Result<Self, ClientError> {
        let hub = Arc::new(Hub::default());
        let connection = Connection::connect(&options, Arc::clone(&hub)).await?;

        Ok(Self {
            inner: Arc::new(ClientState {
                hub,
                connection: Mutex::new(Some(connection)),
                request_timeout: options.request_timeout,
                ids: IdGenerator::default(),
            }),
        })
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        !self.inner.hub.is_closed()
    }

    #[must_use]
    pub fn request_timeout(&self) -> Duration {
        self.inner.request_timeout
    }

    pub fn subscribe(
        &self,
        filter: impl Fn(&GreybelNotification) -> bool + Send + Sync + 'static,
    ) -> Subscription {
        self.inner.hub.subscribe(Box::new(filter))
    }

    pub async fn send<M>(&self, message: &M) -> Result<(), ClientError>
    where
        M: duplex_core::Message<Sender = Greybel>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + Clone
            + Send
            + 'static,
    {
        if !self.is_connected() {
            return Err(ClientError::Disconnect);
        }

        let connection = self.inner.connection.lock().await;
        let connection = connection.as_ref().ok_or(ClientError::Disconnect)?;
        let message = message.clone();

        connection
            .send(Box::new(move |channel| channel.send(&message).map(drop)))
            .await
    }

    pub async fn request<M>(
        &self,
        message: &M,
        matches: impl Fn(&GreybelNotification) -> bool + Send + Sync + 'static,
        timeout: Option<Duration>,
    ) -> Result<GreybelNotification, ClientError>
    where
        M: duplex_core::Message<Sender = Greybel>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + Clone
            + Send
            + 'static,
    {
        let request_id = i32::try_from(M::ID).unwrap_or(i32::MAX);
        let mut subscription = self.subscribe(move |notification| {
            matches(notification)
                || matches!(notification, GreybelNotification::RequestRefusalRpc(refusal) if refusal.request == request_id)
        });

        self.send(message).await?;

        match subscription
            .receive_message(Some(timeout.unwrap_or(self.inner.request_timeout)))
            .await?
        {
            GreybelNotification::RequestRefusalRpc(refusal) => {
                Err(ClientError::RequestRefusal(refusal.reason.into_owned()))
            }
            notification => Ok(notification),
        }
    }

    pub async fn health_check(&self) -> Result<StatusRpc<'static>, ClientError> {
        let notification = self
            .request(
                &HealthCheckRpc {},
                |n| matches!(n, GreybelNotification::StatusRpc(_)),
                None,
            )
            .await?;

        match notification {
            GreybelNotification::StatusRpc(status) => Ok(status),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn terminal_size(&self) -> Result<TerminalSizeReportRpc, ClientError> {
        let notification = self
            .request(
                &TerminalSizeRpc {},
                |n| matches!(n, GreybelNotification::TerminalSizeReportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::TerminalSizeReportRpc(report) => Ok(report),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn terminal_image_capability(&self) -> Result<TerminalImageSupportRpc, ClientError> {
        let notification = self
            .request(
                &TerminalImageCapabilityRpc {},
                |n| matches!(n, GreybelNotification::TerminalImageSupportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::TerminalImageSupportRpc(capability) => Ok(capability),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn profile_capability(&self) -> Result<ProfileSupportRpc, ClientError> {
        let notification = self
            .request(
                &ProfileCapabilityRpc {},
                |n| matches!(n, GreybelNotification::ProfileSupportRpc(_)),
                Some(Self::CAPABILITY_TIMEOUT),
            )
            .await?;

        match notification {
            GreybelNotification::ProfileSupportRpc(capability) => Ok(capability),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn start_deployment(
        &self,
        script: &str,
        arguments: &[String],
        title: Option<&str>,
    ) -> Result<Deployment, ClientError> {
        Deployment::start(self.clone(), script, arguments, title).await
    }

    pub async fn create_context(&self, options: ContextOptions) -> Result<Context, ClientError> {
        Context::create(self.clone(), options).await
    }

    pub async fn shutdown(&self) {
        let connection = self.inner.connection.lock().await.take();

        self.inner.hub.close(None);

        if let Some(connection) = connection {
            connection.close().await;
        }
    }

    fn generate_id(&self) -> String {
        self.inner.ids.generate()
    }
}
