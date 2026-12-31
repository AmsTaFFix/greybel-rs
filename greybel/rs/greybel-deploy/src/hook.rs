use std::time::Duration;

use greyhack_message_hook_client::{Client, ClientError};

use crate::failure::TargetFailure;
use crate::target::{DeployInput, DeployTarget};

pub struct HookTarget<'a> {
    client: &'a Client,
}

impl<'a> HookTarget<'a> {
    const EVENT_TIMEOUT: Duration = Duration::from_secs(120);

    #[must_use]
    pub const fn new(client: &'a Client) -> Self {
        Self { client }
    }
}

impl DeployTarget for HookTarget<'_> {
    const DISPLAY_NAME: &str = "Grey Hack";

    async fn run(
        &self,
        script: &str,
        arguments: &[String],
        title: Option<&str>,
        input: &DeployInput,
        on_line: impl FnMut(&str),
    ) -> Result<Option<String>, TargetFailure> {
        let deployment = self
            .client
            .start_deployment(script, arguments, title)
            .await
            .map_err(|source| TargetFailure::Connection(Box::new(source)))?;
        let end = deployment
            .run(Self::EVENT_TIMEOUT, |prompt| input.respond(prompt), on_line)
            .await
            .map_err(|source| match source {
                ClientError::Disconnect => TargetFailure::Disconnect,
                source => TargetFailure::Connection(Box::new(source)),
            })?;

        Ok(match end {
            Ok(end) => Some(end.error_message).filter(|message| !message.is_empty()),
            Err(error) => Some(error.to_string()),
        })
    }
}
