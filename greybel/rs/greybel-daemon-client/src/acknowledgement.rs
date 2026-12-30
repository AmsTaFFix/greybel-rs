use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use duplex_client::{ClientChannel, VersionRefusal};
use duplex_core::{ClientSide, ErrorCode, Peer, Protocol};
use duplex_transport::Driver;
use futures_channel::oneshot;

pub type Ack<P> = <<P as Peer>::Protocol as Protocol>::Ack;

pub struct Acknowledgement;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenFailure {
    pub code: ErrorCode,
    pub version_refusal: Option<VersionRefusal>,
}

impl OpenFailure {
    const fn from_code(code: ErrorCode) -> Self {
        Self {
            code,
            version_refusal: None,
        }
    }
}

impl fmt::Display for OpenFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.version_refusal {
            Some(refusal) => write!(formatter, "{refusal}"),
            None => formatter.write_str(self.code.message()),
        }
    }
}

impl Acknowledgement {
    pub async fn receive<P: Peer<Side = ClientSide>, D: Driver>(
        channel: &ClientChannel<P, D>,
    ) -> Result<Option<Ack<P>>, OpenFailure>
    where
        Ack<P>: Clone,
    {
        let (sender, receiver) = oneshot::channel();
        let sender = Rc::new(RefCell::new(Some(sender)));
        let settle = move |result: Result<Option<Ack<P>>, OpenFailure>| {
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(result);
            }
        };
        let hooks = [
            channel.subscribe_ack({
                let settle = settle.clone();

                move |active| settle(Ok(active.ack().cloned()))
            }),
            channel.subscribe_failure({
                let settle = settle.clone();

                move |failure| {
                    settle(Err(OpenFailure {
                        code: failure.reason(),
                        version_refusal: failure.version_refusal().cloned(),
                    }));
                }
            }),
            channel.subscribe_close(move |end| settle(Err(OpenFailure::from_code(end.reason())))),
        ];
        let result = receiver
            .await
            .unwrap_or_else(|_| Err(OpenFailure::from_code(ErrorCode::ClosedChannel)));

        for hook in hooks {
            channel.remove_hook(hook);
        }

        result
    }
}
