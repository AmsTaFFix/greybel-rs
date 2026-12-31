#![cfg(all(target_arch = "wasm32", target_os = "unknown"))]

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod runtime_client;
}

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use duplex_core::Role;
use duplex_provider::{Provider, ProviderChannel};
use duplex_provider_driver_worker::EventLoop;
use duplex_scheduler::{Clock as _, WebScheduler};
use duplex_transport::Driver as _;
use greybel_documents_host_provider::protocol::provider::Editor;
use greybel_io::{CensorMode, GuiEventKind, GuiHost, GuiInbox, GuiOp};
use greybel_io_web::PageGuiServer;
use greybel_io_web::protocol::provider::Page;
use greybel_runtime::Runtime;
use greybel_test_support::editor::files::FileEditor;
use greybel_test_support::editor::terminal::TerminalRecorder;
use greybel_test_support::future::poll;
use greybel_test_support::memory::{Memory, MemoryQueue};
use greyhack_world::{PlayerOptions, World, WorldOptions};
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::ServerConnection;
use wasm_bindgen_test::wasm_bindgen_test;

mod editor {
    pub use crate::bindings::runtime_client::*;
}

const MAIN: &str = "file:///project/main.src";

const CLICK: &str = "w = create_window(\"T\")
w.add_button(\"b\")
w.show
e = w.wait_event
print([e.type, e.id])";

struct ScriptPage {
    kind: GuiEventKind,
    id: Option<&'static str>,
    ops: RefCell<Vec<GuiOp>>,
    inbox: Rc<GuiInbox>,
}

impl ScriptPage {
    fn new(kind: GuiEventKind, id: Option<&'static str>) -> Self {
        Self {
            kind,
            id,
            ops: RefCell::default(),
            inbox: Rc::default(),
        }
    }
}

impl GuiHost for ScriptPage {
    fn apply(&self, ops: Vec<GuiOp>, _censor: &[CensorMode]) {
        if ops.contains(&GuiOp::ShowWindow { window: 1 }) {
            self.inbox.push(greybel_io::GuiEvent {
                window: 1,
                id: self.id.map(str::to_owned),
                kind: self.kind,
                values: BTreeMap::new(),
            });
        }

        self.ops.borrow_mut().extend(ops);
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

struct WorkerRun {
    editor: ClientChannel<editor::Editor, Memory>,
    queue: MemoryQueue,
    terminal: Rc<TerminalRecorder>,
    page: Rc<ScriptPage>,
    serve: Pin<Box<dyn Future<Output = ()>>>,
    _documents: ProviderChannel<Editor, Memory>,
    _page: ProviderChannel<Page, Memory>,
    _gui: PageGuiServer,
    _world: WorldServer,
}

impl WorkerRun {
    async fn start(code: &str, page: ScriptPage) -> Self {
        let world = World::generate(&WorldOptions {
            seed: 7,
            networks: 1,
            player: PlayerOptions::default(),
        })
        .await
        .expect("a generated world");
        let server = WorldServer::new(world, Rc::new(WebScheduler))
            .await
            .expect("a world server");
        let connection =
            ServerConnection::open(&server.connect(WebScheduler)).expect("the program connects");
        let (editor_transport, runtime_transport, queue) = Memory::create_transports();
        let runtime = Runtime::with_world(&runtime_transport, connection)
            .expect("the runtime is set up")
            .with_yielder(Rc::new(|| Box::pin(EventLoop::yield_now())));
        let editor = Client::new(&editor_transport, ChannelOptions::default())
            .connect()
            .expect("the editor connects");
        let page_channel = Provider::new(&editor_transport, ChannelOptions::default())
            .listen()
            .expect("the page listens");
        let documents = Provider::new(&editor_transport, ChannelOptions::default())
            .listen()
            .expect("the documents' editor listens");
        let terminal = TerminalRecorder::serve(&page_channel);
        let page = Rc::new(page);
        let gui = PageGuiServer::serve(
            &page_channel,
            queue.transport(Role::Client).driver().scheduler(),
            Rc::clone(&page) as Rc<dyn GuiHost>,
        );

        FileEditor::serve(&documents, &[(MAIN, code)]);

        Self {
            editor,
            queue,
            terminal,
            page,
            serve: Box::pin(runtime.serve()),
            _documents: documents,
            _page: page_channel,
            _gui: gui,
            _world: server,
        }
    }

    fn launch(
        &self,
    ) -> impl Future<Output = Result<editor::Exit, duplex_transport::Error<editor::LaunchFailure>>> + use<>
    {
        self.editor
            .send(&editor::Launch {
                entry: MAIN.into(),
                root: None,
                extensions: vec!["src".to_owned()].into(),
                environment: editor::Environment::Mock {
                    seed: "test".into(),
                    memory_limit: 1024,
                    user: None,
                },
                debug: false,
                stop_on_entry: false,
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
            })
            .expect("the launch is sent")
    }

    fn is_window_shown(&self) -> bool {
        self.page
            .ops
            .borrow()
            .contains(&GuiOp::ShowWindow { window: 1 })
    }

    async fn step(&mut self) {
        let _ = poll(&mut self.serve);

        self.queue.deliver();
        self.queue.advance(Duration::from_millis(50));
        WebScheduler.sleep(Duration::from_millis(1)).await;
    }
}

#[wasm_bindgen_test]
async fn should_respond_to_window_events_in_the_worker_runtime() {
    let mut run = WorkerRun::start(CLICK, ScriptPage::new(GuiEventKind::Click, Some("b"))).await;
    let mut launch = Box::pin(run.launch());
    let mut exit = None;

    for _ in 0..20_000 {
        if let Poll::Ready(result) = poll(&mut launch) {
            exit = Some(result);
            break;
        }

        run.step().await;
    }

    assert_eq!(exit.map(Result::ok), Some(Some(editor::Exit::Completion)));
    assert_eq!(
        run.terminal.print_log.borrow().join("\n"),
        "[\"click\", \"b\"]"
    );
    assert_eq!(
        run.page.ops.borrow().last(),
        Some(&GuiOp::CloseWindow { window: 1 })
    );
}

#[wasm_bindgen_test]
async fn should_terminate_a_loop_of_natives_that_return_at_once_in_the_worker_runtime() {
    // A closed window's `wait_event` and `poll_event` return `null` at once, as in Grey Hack.
    for body in ["w.wait_event", "w.poll_event", "get_shell"] {
        let code = format!(
            "w = create_window(\"T\")\nw.show\ni = 0\nwhile i < 100000\n  {body}\n  i = i + 1\nend while\nprint(\"end\")"
        );
        let mut run = WorkerRun::start(&code, ScriptPage::new(GuiEventKind::Close, None)).await;
        let mut launch = Box::pin(run.launch());
        let mut exit = None;
        let mut is_terminated = false;

        for _ in 0..20_000 {
            if let Poll::Ready(result) = poll(&mut launch) {
                exit = Some(result);
                break;
            }

            run.step().await;

            if !is_terminated && run.is_window_shown() {
                run.editor.send(&editor::Terminate {}).expect("sent");
                is_terminated = true;
            }
        }

        assert_eq!(
            exit.map(Result::ok),
            Some(Some(editor::Exit::Termination)),
            "{body}"
        );
        assert!(run.terminal.print_log.borrow().is_empty(), "{body}");
    }
}
