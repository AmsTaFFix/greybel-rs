use std::rc::Weak;

use duplex_channel::{NextMessage, NextNotification, Responder};
use duplex_provider::PendingConnection;
use duplex_scheduler::Scheduler as _;

use super::{Daemon, Platform};
use crate::protocol::host::{
    DaemonHost, HostCredentials, HostRefusal, HostRouter, Shutdown, Update, UpdateFailure,
    UpdateResult,
};

pub(super) struct HostHandler<P: Platform> {
    daemon: Weak<Daemon<P>>,
    connection: u64,
}

impl<P: Platform> HostHandler<P> {
    pub(super) const fn new(daemon: Weak<Daemon<P>>, connection: u64) -> Self {
        Self { daemon, connection }
    }
}

impl<P: Platform> HostRouter for HostHandler<P> {
    fn handle_connect(
        &self,
        credentials: HostCredentials,
        connection_request: PendingConnection<DaemonHost>,
    ) {
        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };

        if daemon
            .platform
            .connection_policy()
            .authorizes(&credentials.token)
        {
            connection_request.accept(daemon.create_update_service().describe());
        } else {
            connection_request.deny(HostRefusal::InvalidToken);
        }
    }

    fn handle_update(
        &self,
        message: Update,
        responder: Responder<UpdateResult, UpdateFailure>,
        _next: NextMessage<Update>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let version = message.version.map(|version| version.into_owned());
            let requirement = message
                .requirement
                .map(|requirement| requirement.into_owned());

            let connection = self.connection;

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .create_update_service()
                    .update(version.as_deref(), requirement.as_deref(), message.force)
                    .await
                {
                    Ok(result) => {
                        let is_replacement = result.is_replacement;

                        responder.respond(result);

                        if is_replacement {
                            daemon
                                .create_update_service()
                                .stop_after_response(connection)
                                .await;
                        }
                    }
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_shutdown(&self, _message: Shutdown, _next: NextNotification<Shutdown>) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.request_shutdown();
        }
    }
}
