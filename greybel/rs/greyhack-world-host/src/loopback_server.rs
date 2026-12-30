use std::fs::File;
use std::future::pending;
use std::io::{self, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use duplex_provider_driver_stream::{ProviderStream, StreamOptions};
use duplex_scheduler::{Clock, TokioScheduler};
use duplex_transport::StartError;
use greybel_daemon_client::{NativeDriver, TaskReporter};
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::{Database, WorldError};
use greyhack_world_operations::WorldServer;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::Notify;

use crate::options::{Lifetime, ServeOptions};
use crate::protocol::ResetFailure;
use crate::store::WorldStore;
use crate::world_host::{WorldGeneration, WorldHost, WorldSource};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("{0}")]
    Open(#[from] OpenError),
    #[error("port {port} can't be used: {source}")]
    Bind {
        port: u16,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    LocalAddress(#[source] io::Error),
    #[error("{0}")]
    Output(#[source] io::Error),
    #[error("the connection to the daemon can't start: {0}")]
    Supervision(#[source] StartError),
    #[error("{0}")]
    Save(#[source] WorldError),
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    World(#[from] WorldError),
    #[error("{} can't be opened: {source}", path.display())]
    Database {
        path: PathBuf,
        #[source]
        source: WorldError,
    },
}

struct MachineWorldSource {
    options: ServeOptions,
    store: Option<(WorldStore, File)>,
}

impl WorldSource for MachineWorldSource {
    fn regenerate(&self) -> WorldGeneration<'_> {
        Box::pin(async move {
            if self.options.database.is_some() {
                return Err(ResetFailure::Persistent);
            }

            match &self.store {
                Some((store, _)) => store
                    .regenerate(&self.options.seed, LoopbackWorldServer::create_clock())
                    .await
                    .map_err(|error| error.to_string()),
                None => LoopbackWorldServer::generate(&self.options)
                    .await
                    .map_err(|error| error.to_string()),
            }
            .map_err(|message| ResetFailure::Generation { message })
        })
    }

    fn finish_reset(&self) {
        if let Some((store, _)) = &self.store
            && let Some(file) = store.find_file(&self.options.seed)
        {
            store.remove_stale(&self.options.seed, &file);
        }
    }
}

pub struct LoopbackWorldServer {
    options: ServeOptions,
    host: Rc<WorldHost<TokioScheduler>>,
    activity: Rc<Notify>,
}

impl LoopbackWorldServer {
    /// Pausing after a failed accept lets the loop yield.
    const ACCEPT_RETRY: std::time::Duration = std::time::Duration::from_millis(100);

    /// The port is bound before the world opens, so a second server on the same port fails fast.
    pub async fn serve(options: ServeOptions) -> Result<(), ServeError> {
        let listener = TcpListener::bind(("127.0.0.1", options.port))
            .await
            .map_err(|source| ServeError::Bind {
                port: options.port,
                source,
            })?;
        let port = listener
            .local_addr()
            .map_err(ServeError::LocalAddress)?
            .port();
        let (world, store) = Self::open(&options).await?;
        let activity = Rc::new(Notify::new());
        let host = WorldHost::new(
            options.seed.clone(),
            world,
            Box::new(MachineWorldSource {
                options: options.clone(),
                store,
            }),
            TokioScheduler::new(),
            Box::new({
                let activity = Rc::clone(&activity);

                move || activity.notify_waiters()
            }),
        );
        let host = Rc::new(Self {
            options,
            host,
            activity,
        });
        let reporter = TaskReporter::<NativeDriver>::has_supervisor()
            .then(TaskReporter::from_stdio)
            .transpose()
            .map_err(ServeError::Supervision)?;

        if let Some(reporter) = &reporter {
            let activity = Rc::clone(&host.activity);

            reporter.subscribe_retention(move || activity.notify_waiters());
            reporter.report_ready(Some(&format!("127.0.0.1:{port}")));
        } else {
            let mut stdout = io::stdout();

            writeln!(stdout, "{port}")
                .and_then(|()| stdout.flush())
                .map_err(ServeError::Output)?;
        }

        let stop = async {
            match &reporter {
                Some(reporter) => reporter.await_stop_request().await,
                None => pending().await,
            }
        };

        let accepts = async {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    tokio::time::sleep(Self::ACCEPT_RETRY).await;

                    continue;
                };

                if let Ok(transport) = ProviderStream::prepare_tcp(stream, StreamOptions::default())
                    && host.host.attach(transport.transport()).is_ok()
                {
                    let _ = transport.start();
                }
            }
        };

        tokio::select! {
            () = accepts => {}
            () = host.end(reporter.as_ref()) => {}
            () = stop => {}
        }

        host.host.world().save().await.map_err(ServeError::Save)
    }

    /// A supervised server reads the task protocol from standard input, so it has no input lifetime.
    async fn end(&self, reporter: Option<&TaskReporter<NativeDriver>>) {
        match self.options.lifetime() {
            Lifetime::Input if reporter.is_some() => pending().await,
            Lifetime::Input => {
                let mut input = tokio::io::stdin();
                let mut buffer = [0; 64];

                while input.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
            }
            Lifetime::Idle(timeout) => self.wait_for_idle(timeout, reporter).await,
            Lifetime::Endless => pending().await,
        }
    }

    /// Retention prevents idle shutdown while a task prepares to connect.
    async fn wait_for_idle(
        &self,
        timeout: Duration,
        reporter: Option<&TaskReporter<NativeDriver>>,
    ) {
        let is_retained = || reporter.is_some_and(TaskReporter::is_retained);

        loop {
            let activity = self.activity.notified();
            let mut activity = std::pin::pin!(activity);

            activity.as_mut().enable();
            if self.host.connection_count() > 0 || is_retained() {
                activity.await;
                continue;
            }

            tokio::select! {
                () = tokio::time::sleep(timeout) => {
                    if self.host.connection_count() == 0
                        && reporter.is_none_or(TaskReporter::stop_unless_active)
                    {
                        return;
                    }
                }
                () = activity => {}
            }
        }
    }

    async fn generate(options: &ServeOptions) -> Result<WorldServer, WorldError> {
        let world = World::from_seed(&options.seed, &PlayerOptions::default()).await?;

        WorldServer::new(world, Self::create_clock()).await
    }

    async fn open(
        options: &ServeOptions,
    ) -> Result<(WorldServer, Option<(WorldStore, File)>), OpenError> {
        if options.memory {
            return Ok((Self::generate(options).await?, None));
        }

        if let Some(path) = &options.database {
            return Ok((Self::open_database(path, options).await?, None));
        }

        let Some(folder) = options
            .worlds
            .clone()
            .or_else(WorldStore::resolve_default_folder)
        else {
            eprintln!("no data folder is known, so the world stays in memory");

            return Ok((Self::generate(options).await?, None));
        };
        let store = WorldStore::new(folder);

        match store.open(&options.seed, Self::create_clock()).await {
            Ok(world) => Ok((world.server, Some((store, world.lock)))),
            Err(error) => {
                eprintln!("{error}, so the world stays in memory");

                Ok((Self::generate(options).await?, None))
            }
        }
    }

    async fn open_database(
        path: &std::path::Path,
        options: &ServeOptions,
    ) -> Result<WorldServer, OpenError> {
        let exists = path.exists();
        let database = Database::open(&path.to_string_lossy())
            .await
            .map_err(|error| OpenError::Database {
                path: path.to_owned(),
                source: WorldError::from(error),
            })?;

        if exists {
            return Ok(WorldServer::open(database, Self::create_clock()).await?);
        }

        let world = World::from_seed(&options.seed, &PlayerOptions::default()).await?;

        Ok(WorldServer::with_database(world, database, Self::create_clock()).await?)
    }

    fn create_clock() -> Rc<dyn Clock> {
        Rc::new(TokioScheduler::new())
    }
}
