use std::pin::pin;

use duplex_channel::{ChannelOptions, NextMessage, Responder, StreamResponder};
use duplex_provider::{ListenError, Provider, ProviderChannel};
use duplex_transport::{Driver, Transport};
use futures_util::future::{Either, select};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::protocol::{
    Block, Documentation as DocumentationPeer, DocumentationRouter, Overview, Reference, Render,
    Search, SearchResult, Section,
};
use crate::reference::ApiReference;

type ReferenceRequest = (Reference, StreamResponder<Overview, (), Section>);

pub struct Documentation<D: Driver> {
    channel: ProviderChannel<DocumentationPeer, D>,
    requests: UnboundedReceiver<ReferenceRequest>,
}

impl<D: Driver> Documentation<D> {
    pub fn new(transport: &Transport<D>) -> Result<Self, ListenError> {
        let (sender, requests) = mpsc::unbounded_channel();
        let mut provider = Provider::new(transport, ChannelOptions::default());

        DocumentationHandler(sender).attach(&mut provider);

        Ok(Self {
            channel: provider.listen()?,
            requests,
        })
    }

    pub async fn serve(mut self) {
        let mut close_event = pin!(self.channel.close_event());

        loop {
            let (_, responder) = {
                let next = pin!(self.requests.recv());

                match select(next, close_event.as_mut()).await {
                    Either::Left((Some(request), _)) => request,
                    Either::Left((None, _)) | Either::Right(_) => return,
                }
            };
            let reference = ApiReference::instance();
            let mut items = responder.start(reference.overview().clone());

            if items.send_all(reference.sections()).await.is_ok() {
                items.finish();
            }
        }
    }
}

struct DocumentationHandler(UnboundedSender<ReferenceRequest>);

impl DocumentationRouter for DocumentationHandler {
    fn handle_reference(
        &self,
        message: Reference,
        responder: StreamResponder<Overview, (), Section>,
        _next: NextMessage<Reference>,
    ) {
        let _ = self.0.send((message, responder));
    }

    fn handle_search(
        &self,
        message: Search<'static>,
        responder: Responder<SearchResult>,
        _next: NextMessage<Search<'static>>,
    ) {
        responder.respond(ApiReference::instance().search(&message));
    }

    fn handle_render(
        &self,
        message: Render<'static>,
        responder: Responder<Vec<Block>>,
        _next: NextMessage<Render<'static>>,
    ) {
        responder.respond(ApiReference::instance().render(&message));
    }
}
