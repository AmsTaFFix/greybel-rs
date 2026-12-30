#![allow(dead_code)]

pub mod asset_deploy;
pub mod clear_screen;
pub mod deploy_fixture;
pub mod editor;
pub mod game;
#[cfg(feature = "game-tests")]
pub mod hook_desktop;
pub mod host;
pub mod level_program;
pub mod library;
pub mod minor_codec;
pub mod pack_program;
pub mod runtime;
pub mod scene_parity;
#[cfg(feature = "game-tests")]
pub mod script_gui;
pub mod script_page;
pub mod terminal_keys;
pub mod window_image;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::Poll;

use duplex_channel::{ChannelOptions, Exchange};
use duplex_client::{Client, ClientChannel};
use duplex_core::{Message, Role};
use duplex_provider::{Provider, ProviderChannel};
use duplex_transport::Driver;
use editor::{
    BreakpointResolution, Editor, EditorRouter, Exit, Launch, LaunchFailure, ProfileReport, Scopes,
    Step, StepMode, StopNotice, StopReason, Variable, Variables,
};
use futures_util::future::LocalBoxFuture;
use greybel_documents_host_provider::protocol::provider::Editor as DocumentsEditor;
use greybel_interpreter::Clock;
use greybel_io_web::protocol::provider::Page;
use greybel_runtime::{EditorHost, LaunchWorld, Runtime, WorldFactory};
use greybel_test_support::editor::files::FileEditor;
use greybel_test_support::editor::terminal::TerminalRecorder;
use greybel_test_support::future::poll;
use greybel_test_support::game::headless::RUN_TIME;
use greybel_test_support::memory::{ManualScheduler, Memory, MemoryQueue};
use greybel_test_support::world::local::{
    LocalWorld, LocalWorldFactory, PersistentLocalWorldFactory,
};

type ResponseHandle<M> = <<M as Message>::Exchange as Exchange>::Handle;

type Response<M> = <ResponseHandle<M> as Future>::Output;

pub const MAIN: &str = "file:///project/main.src";
pub const LIBRARY: &str = "file:///project/lib.src";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    pub text: String,
    pub line: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    pub reason: StopReason,
    pub line: Option<u32>,
}

pub struct Harness {
    queue: MemoryQueue,
    pub editor: ClientChannel<Editor, Memory>,
    pub stops: Rc<RefCell<Vec<Stop>>>,
    pub logs: Rc<RefCell<Vec<Log>>>,
    pub profiles: Rc<RefCell<Vec<ProfileReport<'static>>>>,
    pub breakpoint_resolutions: Rc<RefCell<Vec<BreakpointResolution<'static>>>>,
    pub terminal: Rc<TerminalRecorder>,
    serve: Pin<Box<dyn Future<Output = ()>>>,
    page: ProviderChannel<Page, Memory>,
    _documents: ProviderChannel<DocumentsEditor, Memory>,
    world_tasks: Option<ManualScheduler>,
}

/// A local world whose connection runs on its own scheduler, which `Harness::wait_by_task` drains first.
struct EagerWorldFactory {
    scheduler: ManualScheduler,
}

impl WorldFactory<ManualScheduler> for EagerWorldFactory {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        _scheduler: ManualScheduler,
    ) -> LocalBoxFuture<'static, LaunchWorld> {
        let seed = seed.to_owned();
        let scheduler = self.scheduler.clone();

        Box::pin(async move {
            let world = LocalWorld::generate(&seed, clock).await;

            LaunchWorld {
                connection: world.connect(scheduler),
                guard: Some(Box::new(world)),
            }
        })
    }
}

impl Harness {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self::with_runtime(files, |runtime| runtime)
    }

    pub fn with_binary_files(files: &[(&str, &str)], binary_files: &[(&str, Vec<u8>)]) -> Self {
        Self::with_runtime_and_binary_files(files, binary_files, |runtime| runtime)
    }

    pub fn with_runtime(
        files: &[(&str, &str)],
        configure: impl FnOnce(Runtime<EditorHost<Memory>>) -> Runtime<EditorHost<Memory>>,
    ) -> Self {
        Self::with_runtime_and_binary_files(files, &[], configure)
    }

    pub fn with_eager_world(files: &[(&str, &str)]) -> Self {
        let world_tasks = ManualScheduler::default();
        let mut harness = Self::with_factory(
            files,
            &[],
            Rc::new(EagerWorldFactory {
                scheduler: world_tasks.clone(),
            }),
            |runtime| runtime,
        );

        harness.world_tasks = Some(world_tasks);

        harness
    }

    pub fn with_shared_world(files: &[(&str, &str)]) -> Self {
        Self::with_factory(
            files,
            &[],
            Rc::new(PersistentLocalWorldFactory::default()),
            |runtime| runtime,
        )
    }

    fn with_runtime_and_binary_files(
        files: &[(&str, &str)],
        binary_files: &[(&str, Vec<u8>)],
        configure: impl FnOnce(Runtime<EditorHost<Memory>>) -> Runtime<EditorHost<Memory>>,
    ) -> Self {
        Self::with_factory(files, binary_files, Rc::new(LocalWorldFactory), configure)
    }

    fn with_factory(
        files: &[(&str, &str)],
        binary_files: &[(&str, Vec<u8>)],
        factory: Rc<dyn WorldFactory<<Memory as Driver>::Scheduler>>,
        configure: impl FnOnce(Runtime<EditorHost<Memory>>) -> Runtime<EditorHost<Memory>>,
    ) -> Self {
        let (editor_transport, runtime_transport, queue) = Memory::create_transports();
        let runtime = Runtime::with_world_factory(&runtime_transport, factory)
            .expect("the runtime is set up");
        let serve = Box::pin(configure(runtime).serve());
        let mut editor = Client::new(&editor_transport, ChannelOptions::default());
        let page = Provider::new(&editor_transport, ChannelOptions::default())
            .listen()
            .expect("the page listens");
        let documents = Provider::new(&editor_transport, ChannelOptions::default())
            .listen()
            .expect("the documents' editor listens");
        let stops = Rc::default();
        let logs = Rc::default();
        let profiles = Rc::default();
        let breakpoint_resolutions = Rc::default();

        StopRecorder {
            stops: Rc::clone(&stops),
            logs: Rc::clone(&logs),
            profiles: Rc::clone(&profiles),
            breakpoint_resolutions: Rc::clone(&breakpoint_resolutions),
        }
        .attach(&mut editor);

        let recorder = TerminalRecorder::serve(&page);

        FileEditor::serve_with_binary_files(&documents, files, binary_files);

        let mut harness = Self {
            queue,
            editor: editor.connect().expect("the editor connects"),
            stops,
            logs,
            profiles,
            breakpoint_resolutions,
            terminal: recorder,
            serve,
            page,
            _documents: documents,
            world_tasks: None,
        };

        harness.settle();

        harness
    }

    fn settle(&mut self) {
        for _ in 0..64 {
            self.poll_serve();
            if self.queue.deliver() == 0 {
                self.poll_serve();
                if self.queue.deliver() == 0 {
                    return;
                }
            }
        }
    }

    pub fn wait<F: Future>(&mut self, future: F) -> F::Output {
        let serve = &mut self.serve;

        self.queue.drive_with(future, || {
            let _ = poll(serve);
        })
    }

    /// Polls the runtime and `future` after every task and every delivered batch, as a Tokio runtime interleaves a
    /// program with its transport's flushes; an eager world responds within one of those tasks.
    pub fn wait_by_task<F: Future>(&mut self, future: F) -> F::Output {
        let mut future = pin!(future);

        loop {
            if let Poll::Ready(output) = poll(&mut future) {
                return output;
            }

            self.poll_serve();

            while self
                .world_tasks
                .as_ref()
                .is_some_and(ManualScheduler::run_task)
            {
                self.poll_serve();
            }

            if !self.queue.run_task() {
                assert!(self.queue.step(), "the future waits for no task or batch");
            }
        }
    }

    pub fn wait_with_advance<F: Future>(
        &mut self,
        future: F,
        step: std::time::Duration,
    ) -> F::Output {
        let serve = &mut self.serve;
        let queue = &self.queue;

        queue.drive_with(future, || {
            let _ = poll(serve);

            queue.advance(step);
        })
    }

    pub fn advance(&self, by: std::time::Duration) {
        self.queue.advance(by);
    }

    pub async fn wait_on_io_with_advance<F: Future>(
        &mut self,
        future: F,
        limit: std::time::Duration,
        step: std::time::Duration,
    ) -> F::Output {
        let mut future = pin!(future);
        let deadline = std::time::Instant::now() + limit;

        while std::time::Instant::now() < deadline {
            if let Poll::Ready(output) = poll(&mut future) {
                return output;
            }

            self.poll_serve();
            self.queue.deliver();
            self.queue.advance(step);
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        panic!("nothing happened within {limit:?}");
    }

    pub async fn wait_on_io<F: Future>(
        &mut self,
        future: F,
        limit: std::time::Duration,
    ) -> F::Output {
        let mut future = pin!(future);
        let deadline = std::time::Instant::now() + limit;

        while std::time::Instant::now() < deadline {
            if let Poll::Ready(output) = poll(&mut future) {
                return output;
            }

            self.poll_serve();
            self.queue.deliver();
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        panic!("nothing happened within {limit:?}");
    }

    pub fn request<M>(&mut self, message: &M) -> Response<M>
    where
        M: Message<Sender = Editor> + duplex_channel::OutboundMessage<typecast_binary::Binary>,
        ResponseHandle<M>: Future,
    {
        let response_future = self.editor.send(message).expect("sent");

        self.wait(response_future)
    }

    pub async fn request_on_io<M>(&mut self, message: &M) -> Response<M>
    where
        M: Message<Sender = Editor> + duplex_channel::OutboundMessage<typecast_binary::Binary>,
        ResponseHandle<M>: Future,
    {
        let response_future = self.editor.send(message).expect("sent");

        self.wait_on_io(response_future, RUN_TIME).await
    }

    pub fn step(&self, mode: StepMode) {
        self.editor.send(&Step { mode }).expect("sent");
    }

    pub fn request_globals(&mut self, frame: u32) -> Vec<Variable> {
        let scopes = self.request(&Scopes { frame }).expect("scopes");

        self.request(&Variables {
            reference: scopes[1].reference,
        })
        .expect("globals")
    }

    pub async fn stops_on_io(&mut self, count: usize, limit: std::time::Duration) {
        let stop_wait = self.create_stop_wait(count);

        self.wait_on_io(stop_wait, limit).await;
    }

    pub fn await_stops(&mut self, count: usize) {
        let stop_wait = self.create_stop_wait(count);

        self.wait(stop_wait);
    }

    pub fn await_stops_by_task(&mut self, count: usize) {
        let stop_wait = self.create_stop_wait(count);

        self.wait_by_task(stop_wait);
    }

    fn create_stop_wait(&self, count: usize) -> impl Future<Output = ()> + use<> {
        let stops = Rc::clone(&self.stops);

        std::future::poll_fn(move |_| {
            if stops.borrow().len() >= count {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
    }

    pub fn run_for(&mut self, rounds: usize) {
        for _ in 0..rounds {
            self.poll_serve();
            self.queue.deliver();
        }
    }

    fn poll_serve(&mut self) {
        let _ = poll(&mut self.serve);
    }

    pub fn page(&self) -> ProviderChannel<Page, Memory> {
        self.page.clone()
    }

    pub fn scheduler(&self) -> ManualScheduler {
        self.queue
            .transport(Role::Client)
            .driver()
            .scheduler()
            .clone()
    }

    pub fn launch(
        &mut self,
        debug: bool,
        stop_on_entry: bool,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_with_variables(debug, stop_on_entry, &[])
    }

    pub fn launch_in_game(
        &mut self,
        port: u16,
        debug: bool,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_capture(port, debug, None)
    }

    pub fn launch_in_game_with_capture(
        &mut self,
        port: u16,
        debug: bool,
        game_capture: Option<editor::GameCapture>,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_options(port, debug, None, game_capture, false, None)
    }

    pub fn launch_in_game_with_profile(
        &mut self,
        port: u16,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_options(
            port,
            false,
            Some(editor::PROFILE_FUNCTIONS),
            None,
            false,
            None,
        )
    }

    pub fn launch_in_game_with_line_profile(
        &mut self,
        port: u16,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_options(
            port,
            false,
            Some(editor::PROFILE_FUNCTIONS | editor::PROFILE_LINES),
            None,
            false,
            None,
        )
    }

    pub fn launch_in_game_pausable(
        &mut self,
        port: u16,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_options(port, false, None, None, true, None)
    }

    pub fn launch_in_game_with_features(
        &mut self,
        port: u16,
        game_capture: Option<editor::GameCapture>,
        features: Vec<editor::Feature>,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.launch_in_game_with_options(port, false, None, game_capture, false, Some(features))
    }

    fn launch_in_game_with_options(
        &mut self,
        port: u16,
        debug: bool,
        profile: Option<u8>,
        game_capture: Option<editor::GameCapture>,
        pausable: bool,
        features: Option<Vec<editor::Feature>>,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.editor
            .send(&Launch {
                entry: MAIN.into(),
                root: None,
                extensions: create_extensions(),
                environment: editor::Environment::Game { port },
                debug,
                stop_on_entry: false,
                params: Vec::new().into(),
                variables: BTreeMap::new(),
                strict_mode: false,
                program_name: "runtime".into(),
                disabled_syntax: None,
                multiline_strings: None,
                profile,
                game_capture,
                pausable: pausable.then_some(true),
                gui_reads: None,
                assets: None,
                terminal_size: None,
                features: features.map(Into::into),
                pack: None,
                streaming: None,
                key_release_delay: None,
            })
            .expect("the launch is sent")
    }

    pub fn launch_with_variables(
        &mut self,
        debug: bool,
        stop_on_entry: bool,
        variables: &[(&str, &str)],
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        let variables = variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();

        self.send_launch(&Launch {
            variables,
            ..create_mock_launch(debug, stop_on_entry)
        })
    }

    pub fn send_launch(
        &mut self,
        launch: &Launch<'static>,
    ) -> impl Future<Output = Result<Exit, duplex_transport::Error<LaunchFailure>>> + use<> {
        self.editor.send(launch).expect("the launch is sent")
    }

    pub fn last_stop(&self) -> Stop {
        self.stops.borrow().last().cloned().expect("a stop")
    }

    pub fn stop_lines(&self) -> Vec<Option<u32>> {
        self.stops.borrow().iter().map(|stop| stop.line).collect()
    }
}

pub fn find_variable<'v>(variables: &'v [Variable], name: &str) -> &'v Variable {
    variables
        .iter()
        .find(|variable| variable.name == name)
        .unwrap_or_else(|| panic!("no {name} in {variables:?}"))
}

struct StopRecorder {
    stops: Rc<RefCell<Vec<Stop>>>,
    logs: Rc<RefCell<Vec<Log>>>,
    profiles: Rc<RefCell<Vec<ProfileReport<'static>>>>,
    breakpoint_resolutions: Rc<RefCell<Vec<BreakpointResolution<'static>>>>,
}

impl EditorRouter for StopRecorder {
    fn handle_stop_notice(
        &self,
        message: editor::StopNoticeRef<'_>,
        _next: duplex_channel::NextNotification<StopNotice>,
    ) {
        self.stops.borrow_mut().push(Stop {
            reason: message.reason,
            line: message.location.as_ref().map(|location| location.line),
        });
    }

    fn handle_log_message(
        &self,
        message: editor::LogMessageRef<'_>,
        _next: duplex_channel::NextNotification<editor::LogMessage<'static>>,
    ) {
        self.logs.borrow_mut().push(Log {
            text: message.text.to_string(),
            line: message.location.as_ref().map(|location| location.line),
        });
    }

    fn handle_profile_report(
        &self,
        message: editor::ProfileReportRef<'_>,
        _next: duplex_channel::NextNotification<ProfileReport>,
    ) {
        self.profiles.borrow_mut().push(message.into_owned());
    }

    fn handle_breakpoint_resolution(
        &self,
        message: editor::BreakpointResolutionRef<'_>,
        _next: duplex_channel::NextNotification<BreakpointResolution>,
    ) {
        self.breakpoint_resolutions
            .borrow_mut()
            .push(message.into_owned());
    }
}

pub fn create_mock_launch(debug: bool, stop_on_entry: bool) -> Launch<'static> {
    Launch {
        entry: MAIN.into(),
        root: None,
        extensions: create_extensions(),
        environment: editor::Environment::Mock {
            seed: "test".into(),
            memory_limit: 1024,
            user: None,
        },
        debug,
        stop_on_entry,
        params: Vec::new().into(),
        variables: BTreeMap::new(),
        strict_mode: false,
        program_name: "myprogram".into(),
        disabled_syntax: None,
        multiline_strings: None,
        profile: None,
        game_capture: None,
        pausable: None,
        gui_reads: None,
        assets: None,
        terminal_size: None,
        features: None,
        pack: None,
        streaming: None,
        key_release_delay: None,
    }
}

pub fn create_extensions() -> std::borrow::Cow<'static, [String]> {
    ["src", "gs", "ms"].map(str::to_owned).to_vec().into()
}
