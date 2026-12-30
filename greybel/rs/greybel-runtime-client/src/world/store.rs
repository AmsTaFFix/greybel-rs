use std::future::Future;

use duplex_client::ClientChannel;
use greybel_daemon_client::{
    LaunchError, NativeDriver, ProgramConnection, ProgramLauncher, ProgramRequest,
};
use greybel_daemon_server::protocol::client::{ChannelRole, Program, TaskKind};

use super::WorldServiceFailure;
use crate::bindings::world_list::WorldListEntry;
use crate::bindings::world_store_client::{
    Admin, DeleteWorld, DeletionFailure, ListWorlds, StoreFailure,
};

/// The daemon ends the world server task when this connection is dropped.
pub(super) struct WorldStoreConnection {
    store: ClientChannel<Admin, NativeDriver>,
    connection: ProgramConnection,
}

impl WorldStoreConnection {
    pub(super) async fn open(
        launcher: &ProgramLauncher,
        arguments: Vec<String>,
    ) -> Result<Self, WorldServiceFailure> {
        let connection = launcher
            .launch(ProgramRequest {
                program: Program::WorldServer,
                arguments,
                kind: TaskKind::WorldAdmin,
                title: "Saved world administration".to_owned(),
                services: Vec::new(),
                relays: vec![ProgramRequest::create_relay::<Admin>(ChannelRole::Provider)],
            })
            .await
            .map_err(Self::map_launch_error)?;
        let store = connection.open_channel().map_err(Self::map_launch_error)?;

        Ok(Self { store, connection })
    }

    fn map_launch_error(error: LaunchError) -> WorldServiceFailure {
        match error {
            LaunchError::Daemon(failure) => WorldServiceFailure::Daemon(failure),
            error @ LaunchError::Start { .. } => WorldServiceFailure::Store {
                message: error.to_string(),
            },
        }
    }

    pub(super) async fn list(&self) -> Result<Vec<WorldListEntry>, WorldServiceFailure> {
        self.await_response(self.store.send(&ListWorlds {}), |failure| match failure {
            StoreFailure::Storage { message } => WorldServiceFailure::Store { message },
        })
        .await
    }

    pub(super) async fn delete(&self, seed: &str) -> Result<WorldListEntry, WorldServiceFailure> {
        self.await_response(
            self.store.send(&DeleteWorld { seed: seed.into() }),
            |failure| match failure {
                DeletionFailure::Absent { seed } => WorldServiceFailure::Absent { seed },
                DeletionFailure::Busy { seed } => WorldServiceFailure::Busy { seed },
                DeletionFailure::Storage { message } => WorldServiceFailure::Store { message },
            },
        )
        .await
    }

    async fn await_response<T, F, M>(
        &self,
        request: Result<M, duplex_transport::Error>,
        map_failure: impl FnOnce(F) -> WorldServiceFailure,
    ) -> Result<T, WorldServiceFailure>
    where
        M: Future<Output = Result<T, duplex_transport::Error<F>>>,
        F: std::fmt::Debug,
    {
        let request = request.map_err(|error| WorldServiceFailure::Store {
            message: error.to_string(),
        })?;

        match self.connection.await_startup(&self.store, request).await {
            Some(Ok(response)) => Ok(response),
            Some(Err(duplex_transport::Error::Failure(failure))) => Err(map_failure(failure)),
            Some(Err(error)) => Err(WorldServiceFailure::Store {
                message: error.to_string(),
            }),
            None => Err(WorldServiceFailure::Store {
                message: self.connection.describe_failure().await.unwrap_or_else(|| {
                    "the world server ended before it served the store".to_owned()
                }),
            }),
        }
    }
}
