use std::collections::BTreeMap;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::Poll;

use duplex_channel::ChannelOptions;
use duplex_client::Client;
use duplex_provider::Provider;
use greybel_documents_host_provider::protocol::provider::Editor as DocumentsEditor;
use greybel_io_web::protocol::provider::Page;
use greybel_runtime::Runtime;
use greybel_test_support::editor::files::FileEditor;
use greybel_test_support::editor::terminal::TerminalRecorder;
use greybel_test_support::future::poll;
use greybel_test_support::game::headless::RUN_TIME;
use greybel_test_support::local::run_local;
use greybel_test_support::world::local::LocalWorldFactory;

use super::MAIN;
use super::requests::EXTENSIONS;

pub mod editor {
    pub use crate::bindings::runtime_client::*;
}

pub use editor::{Exit, RunUser};

pub fn run_in_mock(
    files: &[(&str, &str)],
    user: Option<RunUser>,
) -> (
    Result<editor::Exit, duplex_transport::Error<editor::LaunchFailure>>,
    Vec<String>,
) {
    run_local(async {
        let (editor_transport, runtime_transport, queue) =
            greybel_test_support::memory::Memory::create_transports();
        let runtime = Runtime::with_world_factory(&runtime_transport, Rc::new(LocalWorldFactory))
            .expect("the runtime is set up");
        let mut serve: Pin<Box<dyn Future<Output = ()>>> = Box::pin(runtime.serve());
        let editor = Client::<editor::Editor, _>::new(&editor_transport, ChannelOptions::default())
            .connect()
            .expect("the editor connects");
        let page = Provider::<Page, _>::new(&editor_transport, ChannelOptions::default())
            .listen()
            .expect("the page listens");
        let documents =
            Provider::<DocumentsEditor, _>::new(&editor_transport, ChannelOptions::default())
                .listen()
                .expect("the documents' editor listens");
        let terminal = TerminalRecorder::serve(&page);

        FileEditor::serve(&documents, files);

        let launch = editor
            .send(&editor::Launch {
                entry: MAIN.into(),
                root: None,
                extensions: EXTENSIONS.map(str::to_owned).to_vec().into(),
                environment: editor::Environment::Mock {
                    seed: "split".into(),
                    memory_limit: 1024,
                    user,
                },
                program_name: "split".into(),
                debug: false,
                stop_on_entry: false,
                params: Vec::new().into(),
                variables: BTreeMap::new(),
                strict_mode: false,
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
            .expect("the launch is sent");
        let mut launch = pin!(launch);
        let deadline = std::time::Instant::now() + RUN_TIME;

        while std::time::Instant::now() < deadline {
            if let Poll::Ready(exit) = poll(&mut launch) {
                let print_log = terminal.print_log.borrow().clone();

                return (exit, print_log);
            }

            let _ = poll(&mut serve);

            queue.deliver();
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        panic!("the split program didn't end within {RUN_TIME:?}");
    })
}
