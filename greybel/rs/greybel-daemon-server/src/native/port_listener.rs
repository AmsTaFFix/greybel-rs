use std::io;
use std::rc::Rc;

use futures_channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures_channel::oneshot;
use futures_util::StreamExt as _;
use tokio::net::TcpListener;

use super::daemon::NativeDaemon;
use super::driver::NativeTransport;
use crate::Daemon;

enum PortRequest {
    Release(oneshot::Sender<()>),
    Bind(oneshot::Sender<io::Result<()>>),
}

pub(super) struct PortListener {
    requests: UnboundedSender<PortRequest>,
}

pub(super) struct AcceptLoop {
    listener: TcpListener,
    port: u16,
    requests: UnboundedReceiver<PortRequest>,
}

impl PortListener {
    pub(super) fn new(listener: TcpListener, port: u16) -> (Self, AcceptLoop) {
        let (requests, receiver) = mpsc::unbounded();

        (
            Self { requests },
            AcceptLoop {
                listener,
                port,
                requests: receiver,
            },
        )
    }

    pub(super) async fn release(&self) {
        let (sender, receiver) = oneshot::channel();

        if self
            .requests
            .unbounded_send(PortRequest::Release(sender))
            .is_ok()
        {
            let _ = receiver.await;
        }
    }

    pub(super) async fn bind(&self) -> io::Result<()> {
        let (sender, receiver) = oneshot::channel();

        self.requests
            .unbounded_send(PortRequest::Bind(sender))
            .map_err(|_| io::Error::other("the daemon's accept loop ended"))?;

        receiver
            .await
            .unwrap_or_else(|_| Err(io::Error::other("the daemon's accept loop ended")))
    }
}

impl AcceptLoop {
    /// Lets the loop yield after a failed accept, such as when no file descriptor is left.
    const ACCEPT_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

    pub(super) async fn run(mut self, daemon: Rc<Daemon<NativeDaemon>>) {
        let mut listener = Some(self.listener);

        loop {
            let Some(active_listener) = &listener else {
                match self.requests.next().await {
                    Some(PortRequest::Bind(reply)) => {
                        match TcpListener::bind(("127.0.0.1", self.port)).await {
                            Ok(new_listener) => {
                                listener = Some(new_listener);

                                let _ = reply.send(Ok(()));
                            }
                            Err(error) => {
                                let _ = reply.send(Err(error));

                                return;
                            }
                        }
                    }
                    Some(PortRequest::Release(reply)) => {
                        let _ = reply.send(());
                    }
                    None => return,
                }

                continue;
            };

            tokio::select! {
                accept_result = active_listener.accept() => match accept_result {
                    Ok((stream, _)) => {
                        if let Ok(transport) = NativeTransport::prepare_tcp(stream) {
                            daemon.attach(transport.transport());

                            // A failed start closes both channels, which removes the connection.
                            let _ = transport.start();
                        }
                    }
                    Err(_) => tokio::time::sleep(Self::ACCEPT_RETRY_DELAY).await,
                },
                request = self.requests.next() => match request {
                    Some(PortRequest::Release(reply)) => {
                        listener = None;

                        let _ = reply.send(());
                    }
                    Some(PortRequest::Bind(reply)) => {
                        let _ = reply.send(Ok(()));
                    }
                    None => return,
                },
            }
        }
    }
}
