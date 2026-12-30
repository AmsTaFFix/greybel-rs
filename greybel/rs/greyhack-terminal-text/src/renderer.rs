use std::cell::RefCell;

use duplex_channel::{ChannelOptions, NextMessage, Responder};
use duplex_provider::{ListenError, Provider, ProviderChannel};
use duplex_transport::{Driver, Transport};
use greybel_io::{LineChange, Output, PrintOptions, TextScreen};
use text_mesh_core::LineSplitRule;

use crate::protocol::{
    AnsiOutput, LineLimits, ReadScreen, Render, Renderer as RendererRole, RendererRouter, RichText,
    ScreenOutput, ScreenState, ScreenUpdate, ShowOutput,
};

pub struct Renderer<D: Driver> {
    channel: ProviderChannel<RendererRole, D>,
}

impl<D: Driver> Renderer<D> {
    pub fn new(transport: &Transport<D>) -> Result<Self, ListenError> {
        let mut provider = Provider::new(transport, ChannelOptions::default());

        RenderHandler::default().attach(&mut provider);

        Ok(Self {
            channel: provider.listen()?,
        })
    }

    pub async fn serve(self) {
        self.channel.close_event().await;
    }
}

#[derive(Default)]
struct RenderHandler {
    screen: RefCell<TextScreen>,
}

impl RenderHandler {
    fn show(&self, entries: &[ScreenOutput]) -> ScreenUpdate {
        let mut screen = self.screen.borrow_mut();
        let mut changes = Vec::new();
        let mut has_line_edits = false;

        for entry in entries {
            match entry {
                ScreenOutput::Print {
                    text,
                    new_line,
                    replace,
                } => {
                    for change in screen.print(
                        text,
                        PrintOptions {
                            new_line: *new_line,
                            replace: *replace,
                        },
                    ) {
                        match change {
                            LineChange::Text { text, options } => {
                                changes.push(ScreenOutput::Print {
                                    text,
                                    new_line: options.new_line,
                                    replace: options.replace,
                                });
                            }
                            LineChange::RemoveLines { .. } | LineChange::ReplaceLine { .. } => {
                                has_line_edits = true;
                            }
                        }
                    }
                }
                ScreenOutput::Clear => {
                    screen.clear();
                    changes.push(ScreenOutput::Clear);
                }
            }
        }

        if has_line_edits {
            ScreenUpdate::Redraw {
                text: screen.text(),
            }
        } else {
            ScreenUpdate::Append { changes }
        }
    }
}

impl RendererRouter for RenderHandler {
    fn handle_render(
        &self,
        message: Render<'static>,
        responder: Responder<AnsiOutput>,
        _next: NextMessage<Render<'static>>,
    ) {
        responder.respond(AnsiOutput {
            texts: message
                .texts
                .iter()
                .map(|rich_text: &RichText| {
                    crate::render_ansi_text(
                        &rich_text.text,
                        rich_text.columns,
                        rich_text
                            .line_limits
                            .as_ref()
                            .map_or(LineSplitRule::Game, LineLimits::split_rule),
                    )
                })
                .collect(),
        });
    }

    fn handle_show_output(
        &self,
        message: ShowOutput<'static>,
        responder: Responder<ScreenUpdate>,
        _next: NextMessage<ShowOutput<'static>>,
    ) {
        responder.respond(self.show(&message.entries));
    }

    fn handle_read_screen(
        &self,
        _message: ReadScreen,
        responder: Responder<ScreenState>,
        _next: NextMessage<ReadScreen>,
    ) {
        let entries = self
            .screen
            .borrow()
            .to_output()
            .into_iter()
            .map(|output| match output {
                Output::Print { text, options, .. } => ScreenOutput::Print {
                    text,
                    new_line: options.new_line,
                    replace: options.replace,
                },
                Output::Clear => ScreenOutput::Clear,
            })
            .collect();

        responder.respond(ScreenState { entries });
    }
}
