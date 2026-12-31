use std::any::Any;
use std::borrow::Cow;
use std::rc::{Rc, Weak};

use duplex_channel::Channel;
use duplex_scheduler::Scheduler as _;
use duplex_transport::Driver;
use greybel_io::{GuiEventReport, GuiHost, GuiInbox};

use crate::protocol::provider::{self as protocol, ApplyGuiOps, GuiEvent, Page, ReadGuiEvents};

/// Handlers reference the channel weakly, so it closes once the caller and this server drop it.
pub struct PageGuiServer {
    inbox: Rc<GuiInbox>,
    _channel: Rc<dyn Any>,
}

impl PageGuiServer {
    #[must_use]
    pub fn serve<D: Driver>(
        channel: &Channel<Page, D>,
        scheduler: &D::Scheduler,
        host: Rc<dyn GuiHost>,
    ) -> Self {
        let inbox = host.inbox();
        let strong_channel = Rc::new(channel.clone());
        let weak_channel = Rc::downgrade(&strong_channel);

        channel.handle({
            let host = Rc::clone(&host);
            let inbox = Rc::clone(&inbox);
            let weak_channel = Weak::clone(&weak_channel);
            let scheduler = scheduler.clone();

            move |request: ReadGuiEvents, response, _next| {
                let read = host.read_events(request.count);
                let inbox = Rc::clone(&inbox);
                let weak_channel = Weak::clone(&weak_channel);

                scheduler.spawn(Box::pin(async move {
                    read.await;

                    // Deliver events before the response.
                    while let Some(event) = inbox.try_next() {
                        Self::send(&weak_channel, event);
                    }

                    response.respond(true);
                }));
            }
        });
        channel.subscribe::<protocol::GuiEventReport<'static>>({
            let host = Rc::clone(&host);

            move |message, _next| {
                let message = message.into_owned();

                host.report(GuiEventReport {
                    window: message.window,
                    id: message.id.map(Cow::into_owned),
                    kind: message.kind,
                    values: message.values.map(Cow::into_owned),
                    drop: message.drop,
                });
            }
        });
        channel.subscribe::<ApplyGuiOps>(move |message, _next| {
            let message = message.into_owned();
            let censor = message.censor.map(Cow::into_owned).unwrap_or_default();

            host.apply(message.ops.into_owned(), &censor);
        });

        let server = Self {
            inbox: Rc::clone(&inbox),
            _channel: strong_channel,
        };

        scheduler.spawn(Box::pin(async move {
            while let Some(event) = inbox.next().await {
                Self::send(&weak_channel, event);
            }
        }));

        server
    }

    fn send<D: Driver>(weak_channel: &Weak<Channel<Page, D>>, event: greybel_io::GuiEvent) {
        let Some(channel) = weak_channel.upgrade() else {
            return;
        };
        let _ = channel.send(&GuiEvent {
            window: event.window,
            id: event.id.map(Cow::Owned),
            kind: event.kind,
            values: event.values,
        });
    }
}

impl Drop for PageGuiServer {
    fn drop(&mut self) {
        self.inbox.close();
    }
}
