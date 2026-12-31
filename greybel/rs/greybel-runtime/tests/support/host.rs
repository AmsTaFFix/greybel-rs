use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::TokioScheduler;
use greybel_documents::PathResolution;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::Clock;
use greybel_io::{GuiHost, Io, NullGui, Stdin};
use greybel_runtime::protocol::{
    Environment, HookVersionNotice, Launch, LaunchFailure, LogMessage, StopNotice,
};
use greybel_runtime::{Host, LaunchWorld, WorldFuture};
use greybel_test_support::editor::io::{CapturedStdout, PrintLog, ScriptedStdin};
use greybel_test_support::world::local::LocalWorld;
use greyscript_intrinsics::ServerConnection;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::LocalSet;

pub const MAIN: &str = "/main.src";

pub struct MemoryHost {
    files: Vec<(&'static str, &'static str)>,
    print_log: PrintLog,
    input: Vec<&'static str>,
    stops: UnboundedSender<StopNotice>,
    logs: Rc<RefCell<Vec<String>>>,
    hook_versions: Rc<RefCell<Vec<(String, String)>>>,
    pub has_worlds: bool,
    connections: Rc<RefCell<Vec<ServerConnection>>>,
    pub gui: Option<Rc<dyn GuiHost>>,
    pub stdin: Option<Rc<dyn Stdin>>,
    pub clock: Option<Rc<dyn Clock>>,
}

impl Host for MemoryHost {
    type Provider = MemoryProvider;

    fn provider(&self, resolution: PathResolution) -> MemoryProvider {
        let mut provider = MemoryProvider::with_resolution(resolution);

        for (path, content) in &self.files {
            provider.insert(path, *content);
        }

        provider
    }

    fn io(&self, _key_release_delay: Duration) -> Io {
        Io {
            stdout: Rc::new(CapturedStdout(Rc::clone(&self.print_log))),
            stdin: self
                .stdin
                .clone()
                .unwrap_or_else(|| Rc::new(ScriptedStdin::new(&self.input))),
            gui: self
                .gui
                .clone()
                .unwrap_or_else(|| Rc::new(NullGui::default())),
        }
    }

    fn clock(&self) -> Rc<dyn Clock> {
        self.clock
            .clone()
            .unwrap_or_else(|| Rc::new(TokioScheduler::new()))
    }

    fn create_world(&self, seed: &str) -> WorldFuture {
        let (seed, clock, has_worlds) = (seed.to_owned(), self.clock(), self.has_worlds);
        let connections = Rc::clone(&self.connections);

        Box::pin(async move {
            if !has_worlds {
                return Err(LaunchFailure::Unavailable);
            }

            let world = LocalWorld::generate(&seed, clock).await;
            let connection = world.connect_on_tokio();

            connections.borrow_mut().push(connection.clone());

            Ok(LaunchWorld {
                connection,
                guard: Some(Box::new(world)),
            })
        })
    }

    fn report_stop(&self, notice: &StopNotice) {
        let _ = self.stops.send(notice.clone());
    }

    fn report_log(&self, message: &LogMessage<'_>) {
        self.logs.borrow_mut().push(message.text.to_string());
    }

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        self.hook_versions.borrow_mut().push((
            notice.version.to_string(),
            notice.target_version.to_string(),
        ));
    }
}

pub struct Setup {
    pub host: MemoryHost,
    pub print_log: PrintLog,
    pub stops: UnboundedReceiver<StopNotice>,
    pub logs: Rc<RefCell<Vec<String>>>,
    pub hook_versions: Rc<RefCell<Vec<(String, String)>>>,
    pub connections: Rc<RefCell<Vec<ServerConnection>>>,
}

pub fn create_setup(code: &'static str, input: Vec<&'static str>) -> Setup {
    let (sender, stops) = mpsc::unbounded_channel();
    let print_log = PrintLog::default();
    let logs = Rc::default();
    let hook_versions = Rc::<RefCell<Vec<(String, String)>>>::default();
    let connections = Rc::<RefCell<Vec<ServerConnection>>>::default();

    Setup {
        host: MemoryHost {
            files: vec![(MAIN, code)],
            print_log: Rc::clone(&print_log),
            input,
            stops: sender,
            logs: Rc::clone(&logs),
            hook_versions: Rc::clone(&hook_versions),
            has_worlds: true,
            connections: Rc::clone(&connections),
            gui: None,
            stdin: None,
            clock: None,
        },
        print_log,
        stops,
        logs,
        hook_versions,
        connections,
    }
}

pub fn launch(debug: bool, params: &[&str]) -> Launch<'static> {
    Launch {
        entry: MemoryProvider::create_uri(MAIN).to_string().into(),
        root: None,
        extensions: Cow::Owned(vec!["src".to_owned()]),
        environment: Environment::Mock {
            seed: "test".into(),
            memory_limit: 1024,
            user: None,
        },
        debug,
        stop_on_entry: false,
        params: params
            .iter()
            .map(|param| (*param).to_owned())
            .collect::<Vec<_>>()
            .into(),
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

pub fn run<F: Future>(future: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, future)
}
