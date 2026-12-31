#![allow(dead_code)]

pub mod guide;
pub mod library;
pub mod reader;
pub mod reference;
pub mod search;

use std::future::Future;
use std::pin::Pin;

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use greybel_api_reference::Documentation;
use greybel_test_support::future::poll;
use greybel_test_support::memory::{Memory, MemoryQueue};
use reader::{Block, Overview, Reader, Reference, Render, Search, SearchResult, Section};

pub struct Harness {
    queue: MemoryQueue,
    pub reader: ClientChannel<Reader, Memory>,
    serve: Pin<Box<dyn Future<Output = ()>>>,
}

impl Default for Harness {
    fn default() -> Self {
        Self::new()
    }
}

impl Harness {
    pub fn new() -> Self {
        let (reader_transport, documentation_transport, queue) = Memory::create_transports();
        let documentation =
            Documentation::new(&documentation_transport).expect("the documentation listens");
        let reader = Client::new(&reader_transport, ChannelOptions::default())
            .connect()
            .expect("the reader connects");

        Self {
            queue,
            reader,
            serve: Box::pin(documentation.serve()),
        }
    }

    pub fn wait<F: Future>(&mut self, future: F) -> F::Output {
        let serve = &mut self.serve;

        self.queue.drive_with(future, || {
            let _ = poll(serve);
        })
    }

    pub fn fetch_reference(&mut self) -> (Overview, Vec<Section>) {
        let mut stream = self
            .reader
            .send(&Reference {})
            .expect("the request is sent");

        self.wait(async move {
            let overview = stream.start().await.expect("the overview arrives");
            let mut sections = Vec::new();

            while let Some(section) = stream.next().await {
                sections.push(section.expect("a section arrives"));
            }

            (overview, sections)
        })
    }

    pub fn search(&mut self, query: &str, excluded_tags: &[&str]) -> SearchResult {
        let pending_response = self
            .reader
            .send(&Search {
                query: query.to_owned().into(),
                excluded_tags: excluded_tags
                    .iter()
                    .map(|tag| (*tag).to_owned())
                    .collect::<Vec<_>>()
                    .into(),
            })
            .expect("the search is sent");

        self.wait(pending_response).expect("the search is answered")
    }

    pub fn render(&mut self, markdown: &str) -> Vec<Block> {
        let pending_response = self
            .reader
            .send(&Render {
                markdown: markdown.to_owned().into(),
            })
            .expect("the render is sent");

        self.wait(pending_response).expect("the render is answered")
    }
}
