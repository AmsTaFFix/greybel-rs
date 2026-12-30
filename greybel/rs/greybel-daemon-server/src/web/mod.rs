mod driver;
mod launcher;

use std::path::PathBuf;
use std::rc::Rc;

pub use driver::{WebDriver, WebRolePair, WebTransport};
use duplex_scheduler::WebScheduler;
use duplex_transport::PreparedTransport;
use futures_channel::mpsc;
use futures_util::future::LocalBoxFuture;
use launcher::WorkerLauncher;
use web_sys::MessageChannel;

use crate::protocol::server::{DaemonInfo, StartFailure, TaskDescription};
use crate::{
    ConnectionPolicy, DaemonReplacement, Platform, ProgramEnd, ProgramInstance, ProgramLauncher,
    ProgramLocation, ServiceLink, UnavailableFeature,
};

pub struct WebDaemon {
    launcher: Rc<WorkerLauncher>,
    version: String,
}

impl WebDaemon {
    pub fn accept(version: &str) -> impl Future<Output = Self> + use<> {
        let launcher = WorkerLauncher::accept();
        let version = version.to_owned();

        async move {
            Self {
                launcher: Rc::new(launcher.await),
                version,
            }
        }
    }

    fn create_spawn_failure(message: &str) -> StartFailure {
        StartFailure::Spawn {
            message: format!("the host of the daemon can't start the worker: {message}"),
        }
    }

    fn create_channel() -> Result<MessageChannel, StartFailure> {
        MessageChannel::new().map_err(|_| StartFailure::Spawn {
            message: "this scope can't create message channels".to_owned(),
        })
    }
}

impl Platform for WebDaemon {
    type Driver = WebDriver;

    fn scheduler(&self) -> WebScheduler {
        WebScheduler
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "milliseconds since the epoch are positive and below 2^53"
    )]
    fn now(&self) -> u64 {
        js_sys::Date::now() as u64
    }

    fn connection_policy(&self) -> &dyn ConnectionPolicy {
        self
    }

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = WebDriver> {
        self
    }

    fn replacement(&self) -> Result<&dyn DaemonReplacement, UnavailableFeature> {
        Err(UnavailableFeature::new(
            "this daemon is part of its page; reload the page to update it",
        ))
    }
}

impl ConnectionPolicy for WebDaemon {
    /// The host of the worker decides who connects.
    fn authorizes(&self, _token: &str) -> bool {
        true
    }

    fn info(&self) -> DaemonInfo {
        DaemonInfo {
            version: self.version.clone(),
            pid: 0,
            program_path: String::new(),
            toolchain_folder: None,
        }
    }
}

impl ProgramLauncher for WebDaemon {
    type Driver = WebDriver;

    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>> {
        Box::pin(async move {
            if task.toolchain.is_some() {
                return Err(StartFailure::Toolchain {
                    message: "this daemon installs no toolchains".to_owned(),
                });
            }

            if !self.launcher.has_program(task.program) {
                return Err(StartFailure::MissingProgram {
                    program: task.program,
                    program_folder: String::new(),
                });
            }

            Ok(ProgramLocation {
                path: PathBuf::from(task.program.platform_executable_name()),
                toolchain_version: None,
            })
        })
    }

    fn launch(
        &self,
        task: u64,
        _program: &ProgramLocation,
        description: &TaskDescription,
        services: &[ServiceLink],
    ) -> Result<ProgramInstance<WebDriver>, StartFailure> {
        let main_channel = Self::create_channel()?;
        let mut relays = Vec::with_capacity(services.len());

        for link in services {
            let connection = Self::create_channel()?;

            self.launcher
                .connect(link.service, &connection.port1())
                .map_err(|message| Self::create_spawn_failure(&message))?;
            relays.push((link.channel, connection.port2()));
        }

        let end = self
            .launcher
            .launch(
                task,
                description.program,
                &description.arguments,
                &main_channel.port2(),
                &relays,
            )
            .map_err(|message| Self::create_spawn_failure(&message))?;
        let transport = WebTransport::prepare_port(main_channel.port1());
        let (_log_sender, log) = mpsc::unbounded();
        let launcher = Rc::clone(&self.launcher);

        Ok(ProgramInstance {
            pid: None,
            transport: transport.transport().clone(),
            log,
            start: Box::new(move || {
                // A failed start closes the program's channels.
                let _ = transport.start();

                Box::pin(async move {
                    end.await.unwrap_or(ProgramEnd::Failure {
                        message: "the host of the daemon closed".to_owned(),
                    })
                })
            }),
            kill_callback: Box::new(move || launcher.terminate(task)),
        })
    }

    fn connect_service<'a>(
        &'a self,
        task: u64,
        _endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<PreparedTransport<WebDriver>, String>> {
        Box::pin(async move {
            let connection = Self::create_channel().map_err(|failure| format!("{failure:?}"))?;

            self.launcher.connect(task, &connection.port1())?;

            Ok(WebTransport::prepare_port(connection.port2()))
        })
    }

    fn has_graceful_stop(&self) -> bool {
        false
    }
}
