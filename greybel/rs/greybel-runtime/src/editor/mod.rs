mod error;
mod router;

use std::cell::OnceCell;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use duplex_channel::{Channel, ChannelOptions};
use duplex_client::Client;
use duplex_provider::{Provider, ProviderChannel};
use duplex_transport::{Driver, Transport};
pub use error::SetupError;
use greybel_documents::PathResolution;
use greybel_documents_host_provider::HostProvider;
use greybel_documents_host_provider::protocol::client::Server;
use greybel_interpreter::{Clock, Stdout};
use greybel_io::Io;
use greybel_io_web::protocol::client::{Program, ProgramStart};
use greybel_io_web::{PageGuiChannel, PageScreen, PageStdin, PageStdout};
use greyscript_intrinsics::ServerConnection;
use router::RunnerHandler;

use crate::protocol::{
    BreakpointReport, BreakpointResolution, GameWindowCover, HookVersionNotice, LaunchFailure,
    LogMessage, ProfileReport, Runner, RunnerRouter as _, StopNotice,
};
use crate::runtime::{Host, Runtime};
use crate::world::{LaunchWorld, WorldFactory, WorldFuture};

pub struct EditorHost<D: Driver> {
    /// Set once the channel's handlers, which refer to this host, are registered.
    runner: OnceCell<ProviderChannel<Runner, D>>,
    program: Channel<Program, D>,
    gui: PageGuiChannel<D>,
    server: Channel<Server, D>,
    scheduler: D::Scheduler,
    world: Option<ServerConnection>,
    worlds: Option<Rc<dyn WorldFactory<D::Scheduler>>>,
}

impl<D: Driver> Runtime<EditorHost<D>> {
    pub fn new(transport: &Transport<D>) -> Result<Self, SetupError> {
        Self::from_transport(transport, None, None)
    }

    pub fn with_world(
        transport: &Transport<D>,
        world: ServerConnection,
    ) -> Result<Self, SetupError> {
        Self::from_transport(transport, Some(world), None)
    }

    pub fn with_world_factory(
        transport: &Transport<D>,
        worlds: Rc<dyn WorldFactory<D::Scheduler>>,
    ) -> Result<Self, SetupError> {
        Self::from_transport(transport, None, Some(worlds))
    }

    fn from_transport(
        transport: &Transport<D>,
        world: Option<ServerConnection>,
        worlds: Option<Rc<dyn WorldFactory<D::Scheduler>>>,
    ) -> Result<Self, SetupError> {
        let program = Client::new(transport, ChannelOptions::default())
            .connect()?
            .into_channel();
        let server = Client::new(transport, ChannelOptions::default())
            .connect()?
            .into_channel();
        let (runtime, controller) = Self::with_host(EditorHost {
            runner: OnceCell::new(),
            gui: PageGuiChannel::new(&program),
            program,
            server,
            scheduler: transport.driver().scheduler().clone(),
            world,
            worlds,
        });
        let mut provider = Provider::new(transport, ChannelOptions::default());

        RunnerHandler(controller).attach(&mut provider);

        let runner = provider.listen()?;

        runtime.host().runner.get_or_init(|| runner);

        Ok(runtime)
    }
}

impl<D: Driver> EditorHost<D> {
    fn runner(&self) -> &ProviderChannel<Runner, D> {
        self.runner
            .get()
            .expect("the runner's channel is set before the runtime is returned")
    }
}

impl<D: Driver> Host for EditorHost<D> {
    type Provider = HostProvider<D>;

    fn provider(&self, resolution: PathResolution) -> HostProvider<D> {
        HostProvider::new(self.server.clone(), resolution)
    }

    fn io(&self, key_release_delay: Duration) -> Io {
        let stdout: Rc<dyn Stdout> = Rc::new(PageStdout::new(
            PageScreen::new(&self.program),
            self.scheduler.clone(),
        ));
        let stdin = Rc::new(
            PageStdin::new(&self.program, self.scheduler.clone(), Rc::clone(&stdout))
                .with_key_release_delay(key_release_delay),
        );

        Io {
            stdout,
            stdin,
            gui: self.gui.start(),
        }
    }

    fn report_program_start(&self) {
        let _ = self.program.send(&ProgramStart {});
    }

    fn clock(&self) -> Rc<dyn Clock> {
        Rc::new(self.scheduler.clone())
    }

    fn create_world(&self, seed: &str) -> WorldFuture {
        if let Some(world) = &self.world {
            let world = LaunchWorld::new(world.clone());

            return Box::pin(async move { Ok(world) });
        }

        let generation = self
            .worlds
            .as_ref()
            .map(|worlds| worlds.create(seed, self.clock(), self.scheduler.clone()));

        Box::pin(async move {
            match generation {
                Some(generation) => Ok(generation.await),
                None => Err(LaunchFailure::Unavailable),
            }
        })
    }

    fn report_stop(&self, notice: &StopNotice) {
        let _ = self.runner().send(notice);
    }

    fn report_log(&self, message: &LogMessage<'_>) {
        let _ = self.runner().send(message);
    }

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        let _ = self.runner().send(notice);
    }

    fn report_profile(&self, report: &ProfileReport<'_>) {
        let _ = self.runner().send(report);
    }

    fn report_breakpoint_resolution(&self, resolution: &BreakpointResolution<'_>) {
        let _ = self.runner().send(resolution);
    }

    fn report_breakpoints(&self, report: &BreakpointReport<'_>) {
        let _ = self.runner().send(report);
    }

    fn report_game_window_cover(&self, cover: &GameWindowCover) {
        let _ = self.runner().send(cover);
    }

    fn close_event(&self) -> impl Future<Output = ()> + 'static {
        let close_event = self.runner().close_event();

        async move {
            close_event.await;
        }
    }
}
