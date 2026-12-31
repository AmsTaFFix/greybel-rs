#![allow(dead_code)]

#[cfg(feature = "image")]
pub mod image;
pub mod report;
pub mod terminal;
pub mod view;

use std::future::Future;
use std::pin::Pin;

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use greybel_test_support::future::poll;
use greybel_test_support::memory::{Memory, MemoryQueue};
use greyhack_terminal_text::Renderer;
use terminal::{
    LineLimits, ReadScreen, Render, RichText, ScreenOutput, ScreenUpdate, ShowOutput, Terminal,
};

pub struct Harness {
    queue: MemoryQueue,
    pub terminal: ClientChannel<Terminal, Memory>,
    serve: Pin<Box<dyn Future<Output = ()>>>,
}

impl Harness {
    pub fn new() -> Self {
        let (terminal_transport, renderer_transport, queue) = Memory::create_transports();
        let renderer = Renderer::new(&renderer_transport).expect("the renderer listens");
        let terminal = Client::new(&terminal_transport, ChannelOptions::default())
            .connect()
            .expect("the terminal connects");

        Self {
            queue,
            terminal,
            serve: Box::pin(renderer.serve()),
        }
    }

    pub fn render(&mut self, texts: &[(&str, u16)]) -> Vec<String> {
        self.render_with_limits(texts, None)
    }

    pub fn render_with_limits(
        &mut self,
        texts: &[(&str, u16)],
        line_limits: Option<LineLimits>,
    ) -> Vec<String> {
        let response_future = self
            .terminal
            .send(&Render {
                texts: texts
                    .iter()
                    .map(|&(text, columns)| RichText {
                        text: text.into(),
                        columns,
                        line_limits,
                    })
                    .collect(),
            })
            .expect("the request is sent");
        let serve = &mut self.serve;
        let render_result = self
            .queue
            .drive_with(response_future, || {
                let _ = poll(serve);
            })
            .expect("the renderer responds");

        render_result.texts
    }

    pub fn show(&mut self, entries: Vec<ScreenOutput>) -> ScreenUpdate {
        let response_future = self
            .terminal
            .send(&ShowOutput {
                entries: entries.into(),
            })
            .expect("the request is sent");
        let serve = &mut self.serve;

        self.queue
            .drive_with(response_future, || {
                let _ = poll(serve);
            })
            .expect("the renderer responds")
    }

    pub fn read_screen(&mut self) -> Vec<ScreenOutput> {
        let response_future = self
            .terminal
            .send(&ReadScreen {})
            .expect("the request is sent");
        let serve = &mut self.serve;

        self.queue
            .drive_with(response_future, || {
                let _ = poll(serve);
            })
            .expect("the renderer responds")
            .entries
    }

    pub fn print(&mut self, text: &str) -> ScreenUpdate {
        self.show(vec![ScreenOutput::Print {
            text: text.into(),
            new_line: true,
            replace: false,
        }])
    }
}
