use std::collections::BTreeMap;
use std::path::Path;
use std::pin::{Pin, pin};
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
use greybel_test_support::game::headless::{Game, RUN_TIME};
use greybel_test_support::local::run_local;

use super::MAIN;
use super::requests::EXTENSIONS;

mod runtime {
    pub use crate::bindings::runtime_client::*;
}

pub fn run_game_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(u16) -> F,
) {
    run_local(async {
        let (game, client) = Game::start_with_player(folder).await;

        client.shutdown().await;
        test(game.port()).await;
    });
}

pub async fn run_in_game(port: u16, code: &str) -> (bool, Vec<String>) {
    let (editor_transport, runtime_transport, queue) =
        greybel_test_support::memory::Memory::create_transports();
    let runtime = Runtime::new(&runtime_transport).expect("the runtime is set up");
    let mut serve: Pin<Box<dyn Future<Output = ()>>> = Box::pin(runtime.serve());
    let editor = Client::<runtime::Editor, _>::new(&editor_transport, ChannelOptions::default())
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

    FileEditor::serve(&documents, &[(MAIN, code)]);

    let launch = editor
        .send(&runtime::Launch {
            entry: MAIN.into(),
            root: None,
            extensions: EXTENSIONS.map(str::to_owned).to_vec().into(),
            environment: runtime::Environment::Game { port },
            program_name: "builder".into(),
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
            features: None,
            pack: None,
            streaming: None,
            key_release_delay: None,
            terminal_size: None,
        })
        .expect("the launch is sent");
    let mut launch = pin!(launch);
    let deadline = std::time::Instant::now() + RUN_TIME;

    while std::time::Instant::now() < deadline {
        if let Poll::Ready(exit) = poll(&mut launch) {
            let print_log = terminal.print_log.borrow().clone();

            return (exit == Ok(runtime::Exit::Completion), print_log);
        }

        let _ = poll(&mut serve);

        queue.deliver();
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    panic!("the check didn't end within {RUN_TIME:?}");
}
