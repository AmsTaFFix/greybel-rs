use std::time::Duration;

use typedef_core::Bytes;

use super::{Client, ClientError, Subscription};
use crate::protocol::greyhack::{
    DeployCompletionRpc, DeployInputRpc, DeploySessionRpc, DisposeDeploySessionRpc,
};
use crate::protocol::{GreybelNotification, Payload};

#[derive(Debug)]
pub struct Deployment {
    client: Client,
    session_id: String,
    events: Subscription,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeployEvent {
    Prompt(String),
    /// The hook removes this line from terminal output.
    Progress(String),
    Finish(DeployEnd),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployEnd {
    pub error_message: String,
    pub output: String,
}

impl From<DeployCompletionRpc<'_>> for DeployEnd {
    fn from(message: DeployCompletionRpc<'_>) -> Self {
        Self {
            error_message: message.error_message.into_owned(),
            output: message.output.decode_text(),
        }
    }
}

impl Deployment {
    pub(super) async fn start(
        client: Client,
        script: &str,
        arguments: &[String],
        title: Option<&str>,
    ) -> Result<Self, ClientError> {
        let session_id = client.generate_id();
        let id = session_id.clone();
        let events = client.subscribe(move |notification| {
            matches!(
                notification,
                GreybelNotification::DeployPromptRpc(_)
                    | GreybelNotification::DeployProgressRpc(_)
                    | GreybelNotification::DeployCompletionRpc(_)
            ) && notification.session_id() == Some(id.as_str())
                || matches!(notification, GreybelNotification::RequestRefusalRpc(refusal) if refusal.key == id)
        });

        client
            .send(&DeploySessionRpc {
                session_id: session_id.clone().into(),
                script: Bytes::from_text(script),
                arguments: arguments.to_vec().into(),
                title: title.map(|title| title.to_owned().into()),
            })
            .await?;

        Ok(Self {
            client,
            session_id,
            events,
        })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.session_id
    }

    pub async fn receive(&mut self, timeout: Option<Duration>) -> Result<DeployEvent, ClientError> {
        match self.events.receive_message(timeout).await? {
            GreybelNotification::DeployPromptRpc(message) => {
                Ok(DeployEvent::Prompt(message.line.decode_text()))
            }
            GreybelNotification::DeployProgressRpc(message) => {
                Ok(DeployEvent::Progress(message.line.decode_text()))
            }
            GreybelNotification::DeployCompletionRpc(message) => {
                Ok(DeployEvent::Finish(DeployEnd::from(message)))
            }
            GreybelNotification::RequestRefusalRpc(refusal) => {
                Err(ClientError::RequestRefusal(refusal.reason.into_owned()))
            }
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn send_input(&self, input: &str) -> Result<(), ClientError> {
        self.client
            .send(&DeployInputRpc {
                session_id: self.session_id.clone().into(),
                input: Bytes::from_text(input),
            })
            .await
    }

    /// Stops the script; the hook then sends [`DeployEvent::Finish`].
    pub async fn dispose(&self) -> Result<(), ClientError> {
        self.client
            .send(&DisposeDeploySessionRpc {
                session_id: self.session_id.clone().into(),
            })
            .await
    }

    pub async fn run<E>(
        mut self,
        timeout: Duration,
        mut respond: impl FnMut(&str) -> Result<String, E>,
        mut progress: impl FnMut(&str),
    ) -> Result<Result<DeployEnd, E>, ClientError> {
        let mut failure = None;

        loop {
            match self.receive(Some(timeout)).await {
                Ok(DeployEvent::Prompt(line)) => match respond(&line) {
                    Ok(input) => self.send_input(&input).await?,
                    Err(error) => {
                        failure = Some(error);
                        self.dispose().await?;
                    }
                },
                Ok(DeployEvent::Progress(line)) => progress(&line),
                Ok(DeployEvent::Finish(end)) => {
                    return Ok(failure.map_or(Ok(end), Err));
                }
                Err(error) => {
                    let _ = self.dispose().await;

                    return Err(error);
                }
            }
        }
    }
}
