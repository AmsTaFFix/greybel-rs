use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use std::{io, thread};

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use duplex_client_driver_stream::{ClientStream, StreamDriver, StreamOptions};
use duplex_core::ErrorCode;
use duplex_transport::Transport;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::task::LocalSet;

use super::hub::Hub;
use super::{ClientError, ClientOptions};
use crate::protocol::GreybelNotification;
use crate::protocol::greyhack::Greybel;

type HookDriver = StreamDriver<ClientStream>;

pub(crate) type SendOperation = Box<
    dyn FnOnce(&ClientChannel<Greybel, HookDriver>) -> Result<(), duplex_transport::Error> + Send,
>;

/// A hook that stops reading must not block shutdown.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

type Delivery = (SendOperation, oneshot::Sender<Result<(), ClientError>>);

#[derive(Debug)]
pub(crate) struct Connection {
    requests: mpsc::UnboundedSender<Delivery>,
    completion: oneshot::Receiver<()>,
}

impl Connection {
    pub(crate) async fn connect(
        options: &ClientOptions,
        hub: Arc<Hub>,
    ) -> Result<Self, ClientError> {
        let (ready, acknowledgement) = oneshot::channel();
        let (requests, deliveries) = mpsc::unbounded_channel();
        let (completion_sender, completion) = oneshot::channel();
        let options = options.clone();

        thread::Builder::new()
            .name("greyhack message hook".to_owned())
            .spawn(move || {
                let _completion_sender = completion_sender;
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready.send(Err(ClientError::Io(error)));

                        hub.close(None);

                        return;
                    }
                };

                let reason = LocalSet::new()
                    .block_on(&runtime, run(options, Arc::clone(&hub), deliveries, ready));

                hub.close(reason);
            })?;
        acknowledgement
            .await
            .map_err(|_| ClientError::Disconnect)??;

        Ok(Self {
            requests,
            completion,
        })
    }

    pub(crate) async fn close(self) {
        drop(self.requests);

        let _ = self.completion.await;
    }

    pub(crate) async fn send(&self, outbound: SendOperation) -> Result<(), ClientError> {
        let (reply, outcome) = oneshot::channel();

        self.requests
            .send((outbound, reply))
            .map_err(|_| ClientError::Disconnect)?;

        outcome.await.map_err(|_| ClientError::Disconnect)?
    }
}

/// Dropping the transport discards what its driver has not written yet.
async fn flush(transport: &Transport<HookDriver>) {
    let _ = tokio::time::timeout(FLUSH_TIMEOUT, transport.drain()).await;
}

async fn connect(options: &ClientOptions) -> Result<TcpStream, ClientError> {
    let addr = format!("{}:{}", options.host, options.port);
    let attempts = options.connect_attempts.max(1);
    let mut attempt = 1;

    loop {
        match TcpStream::connect(&addr).await {
            Ok(stream) => return Ok(stream),
            Err(source) if attempt >= attempts => {
                return Err(ClientError::Connect {
                    addr,
                    attempts,
                    source,
                });
            }
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(options.retry_delay).await;
            }
        }
    }
}

async fn run(
    options: ClientOptions,
    hub: Arc<Hub>,
    mut deliveries: mpsc::UnboundedReceiver<Delivery>,
    ready: oneshot::Sender<Result<(), ClientError>>,
) -> Option<ErrorCode> {
    let owner = match connect(&options)
        .await
        .and_then(|stream| Ok(ClientStream::prepare_tcp(stream, StreamOptions::default())?))
    {
        Ok(owner) => owner,
        Err(error) => {
            let _ = ready.send(Err(error));

            return None;
        }
    };
    let mut client = Client::<Greybel, _>::new(owner.transport(), ChannelOptions::default());

    GreybelNotification::attach(&mut client, move |notification| hub.dispatch(&notification));

    let ready = Rc::new(RefCell::new(Some(ready)));

    client.subscribe_ack({
        let ready = Rc::clone(&ready);

        move |_| {
            if let Some(ready) = ready.borrow_mut().take() {
                let _ = ready.send(Ok(()));
            }
        }
    });
    client.subscribe_failure({
        let ready = Rc::clone(&ready);

        move |failure| {
            if let Some(ready) = ready.borrow_mut().take() {
                let _ = ready.send(Err(ClientError::Refusal(failure.reason())));
            }
        }
    });

    let connection = client
        .connect()
        .map_err(io::Error::other)
        .and_then(|channel| Ok((channel, owner.start().map_err(io::Error::other)?)));
    let (channel, transport) = match connection {
        Ok(connection) => connection,
        Err(error) => {
            if let Some(ready) = ready.borrow_mut().take() {
                let _ = ready.send(Err(ClientError::Io(error)));
            }

            return None;
        }
    };

    loop {
        tokio::select! {
            item = deliveries.recv() => match item {
                Some((outbound, reply)) => {
                    let _ = reply.send(outbound(&channel).map_err(ClientError::from));
                }
                None => {
                    // The .NET message hook discards notifications received in the same batch as the close.
                    flush(&transport).await;
                    channel.close(ErrorCode::ClosedChannel);
                    flush(&transport).await;
                    break;
                }
            },
            _ = channel.close_event() => break,
        }
    }

    if let Some(ready) = ready.borrow_mut().take() {
        let _ = ready.send(Err(ClientError::Disconnect));
    }

    channel.close_reason()
}
