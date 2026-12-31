use std::cell::RefCell;
use std::rc::Rc;

use duplex_channel::{ChannelOptions, NextMessage, NextNotification, Responder, WeakChannel};
use duplex_provider::{ListenError, Provider, ProviderChannel};
use duplex_transport::{Driver, Transport};
use greybel_io::OutputRef;
use greybel_terminal_extension::TerminalSize;
use text_mesh_core::LineSplitRule;

use crate::protocol::io::{
    self, OutputBatch, OutputBatchRef, PageRouter, ShowScreen, ShowScreenRef,
};
use crate::protocol::terminal::{
    Draw, Image, Paint, Redraw, Scene, ScreenText, Scroll, SetLineLimits, SetRegionCollapse,
    SetTerminalSize, TextureFailure, TextureSet, Textures, View, ViewRouter,
};
use crate::terminal::Terminal;

pub struct TerminalService<D: Driver> {
    view: ProviderChannel<View, D>,
    _page: ProviderChannel<io::Page, D>,
}

impl<D: Driver> TerminalService<D> {
    pub fn new(
        view_transport: &Transport<D>,
        page_transport: &Transport<D>,
    ) -> Result<Self, ListenError> {
        let mut view = Provider::new(view_transport, ChannelOptions::default());
        let mut page = Provider::new(page_transport, ChannelOptions::default());
        let state = Rc::new(TerminalState {
            terminal: RefCell::new(Terminal::new()),
            view: view.weak_channel(),
        });

        ViewHandler(Rc::clone(&state)).attach(&mut view);
        PageHandler(state).attach(&mut page);

        Ok(Self {
            view: view.listen()?,
            _page: page.listen()?,
        })
    }

    pub async fn serve(self) {
        self.view.close_event().await;
    }
}

struct TerminalState<D: Driver> {
    terminal: RefCell<Terminal>,
    view: WeakChannel<View, D>,
}

impl<D: Driver> TerminalState<D> {
    fn redraw(&self) {
        if let Some(view) = self.view.upgrade() {
            let _ = view.send(&Redraw {});
        }
    }

    fn report(&self, text: String) {
        self.redraw();

        if let Some(view) = self.view.upgrade() {
            let _ = view.send(&ScreenText { text: text.into() });
        }
    }
}

struct ViewHandler<D: Driver>(Rc<TerminalState<D>>);

impl<D: Driver> ViewRouter for ViewHandler<D> {
    fn handle_textures(
        &self,
        _message: Textures,
        responder: Responder<TextureSet, TextureFailure>,
        _next: NextMessage<Textures>,
    ) {
        match Terminal::load_textures() {
            Ok(textures) => responder.respond(textures),
            Err(failure) => responder.fail(failure),
        }
    }

    fn handle_draw(&self, message: Draw, responder: Responder<Scene>, _next: NextMessage<Draw>) {
        responder.respond(self.0.terminal.borrow_mut().draw(&message.viewport));
    }

    fn handle_paint(&self, message: Paint, responder: Responder<Image>, _next: NextMessage<Paint>) {
        responder.respond(self.0.terminal.borrow_mut().paint(&message.viewport));
    }

    fn handle_scroll(&self, message: Scroll, _next: NextNotification<Scroll>) {
        self.0.terminal.borrow_mut().scroll_by(message.delta);
    }

    fn handle_set_line_limits(
        &self,
        message: SetLineLimits,
        _next: NextNotification<SetLineLimits>,
    ) {
        let split_rule = message
            .limits
            .map_or(LineSplitRule::Game, |limits| limits.split_rule());

        self.0.terminal.borrow_mut().set_split_rule(split_rule);

        self.0.redraw();
    }

    fn handle_set_region_collapse(
        &self,
        message: SetRegionCollapse,
        _next: NextNotification<SetRegionCollapse>,
    ) {
        self.0
            .terminal
            .borrow_mut()
            .set_region_collapse(message.is_collapsed);

        self.0.redraw();
    }

    fn handle_set_terminal_size(
        &self,
        message: SetTerminalSize,
        _next: NextNotification<SetTerminalSize>,
    ) {
        self.0.terminal.borrow_mut().set_size(
            message
                .size
                .map(|size| TerminalSize::new(size.width, size.height)),
        );

        self.0.redraw();
    }
}

struct PageHandler<D: Driver>(Rc<TerminalState<D>>);

impl<D: Driver> PageRouter for PageHandler<D> {
    fn handle_output_batch(
        &self,
        message: OutputBatchRef<'_>,
        _next: NextNotification<OutputBatch>,
    ) {
        let output: Vec<_> = message
            .entries
            .into_iter()
            .map(OutputRef::into_owned)
            .collect();

        let text = self.0.terminal.borrow_mut().show(&output);

        self.0.report(text);
    }

    fn handle_show_screen(&self, message: ShowScreenRef<'_>, _next: NextNotification<ShowScreen>) {
        let output: Vec<_> = message
            .entries
            .into_iter()
            .map(OutputRef::into_owned)
            .collect();
        let text = self.0.terminal.borrow_mut().show_screen(&output);

        self.0.report(text);
    }
}
