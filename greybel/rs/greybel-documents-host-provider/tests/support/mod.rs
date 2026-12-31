#![allow(dead_code)]

use std::rc::Rc;

use duplex_channel::Channel;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_host_provider::HostProvider;
use greybel_documents_host_provider::protocol::client::Server;
use greybel_documents_host_provider::protocol::provider::{Editor, ReadFile};
use greybel_test_support::editor::files::FileEditor;
use greybel_test_support::memory::{Memory, MemoryQueue};

/// The editor channel stays open for the harness lifetime.
pub struct HostHarness {
    pub provider: HostProvider<Memory>,
    pub files: Rc<FileEditor>,
    queue: MemoryQueue,
    editor: Channel<Editor, Memory>,
}

impl HostHarness {
    pub fn drive<F: Future>(&self, future: F) -> F::Output {
        self.queue.drive(future)
    }
}

pub fn connect(files: &[(&str, &str)]) -> HostHarness {
    connect_with_resolution(files, &["src"])
}

pub fn connect_with_resolution(files: &[(&str, &str)], extensions: &[&str]) -> HostHarness {
    let (provider, editor, queue) = Memory::create_channel_pair::<Server, Editor>();
    let files = FileEditor::serve(&editor, files);
    let provider = HostProvider::new(
        provider.into_channel(),
        PathResolution::new(extensions.iter().copied()),
    )
    .with_folders([parse_uri("file:///work")]);

    HostHarness {
        provider,
        files,
        queue,
        editor: editor.into_channel(),
    }
}

pub fn connect_with_extensions() -> HostHarness {
    connect_with_resolution(FILES, &["src", "ms"])
}

pub fn connect_to_failing_editor() -> (HostProvider<Memory>, MemoryQueue, Channel<Editor, Memory>) {
    let (provider, editor, queue) = Memory::create_channel_pair::<Server, Editor>();

    editor.handle(|_: ReadFile, response, _next| drop(response));

    (
        HostProvider::new(provider.into_channel(), PathResolution::new(["src"])),
        queue,
        editor.into_channel(),
    )
}

pub fn parse_uri(value: &str) -> Uri {
    Uri::parse(value).expect("a URI")
}

pub const FILES: &[(&str, &str)] = &[
    (
        "file:///work/main.src",
        "#import lib from \"lib\"\nprint lib",
    ),
    ("file:///work/lib.src", "lib = 1"),
    ("file:///work/My%20Folder/a.src", "a = 1"),
];
