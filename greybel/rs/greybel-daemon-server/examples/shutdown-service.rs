use std::cell::Cell;
use std::convert::Infallible;
use std::io;
use std::process::ExitCode;
use std::rc::Rc;

use duplex_channel::{ChannelOptions, NextMessage, NextNotification, Responder};
use duplex_client::Client;
use duplex_client_driver_worker::process::{ClientProcess, Worker};
use duplex_core::ErrorCode;
use greybel_daemon_server::protocol::program::{Program, ProgramRouter, Ready, Retain, Stop};
use tokio::sync::Notify;

struct ShutdownService {
    retain_count: Cell<u32>,
    shutdown: Rc<Notify>,
}

impl ProgramRouter for ShutdownService {
    fn handle_stop(&self, _message: Stop, _next: NextNotification<Stop>) {
        self.shutdown.notify_one();
    }

    fn handle_retain(
        &self,
        _message: Retain,
        responder: Responder<bool, Infallible>,
        _next: NextMessage<Retain>,
    ) {
        self.retain_count.set(self.retain_count.get() + 1);

        if self.retain_count.get() == 1 {
            responder.respond(true);
        } else {
            drop(responder);
            self.shutdown.notify_one();
        }
    }
}

fn main() -> ExitCode {
    Worker::new().serve(ClientProcess, |transport| {
        let mut client = Client::<Program, _>::new(transport, ChannelOptions::default());
        let shutdown = Rc::new(Notify::new());

        ShutdownService {
            retain_count: Cell::new(0),
            shutdown: Rc::clone(&shutdown),
        }
        .attach(&mut client);

        let channel = client
            .connect()
            .map_err(|error| io::Error::other(error.to_string()))?;

        Ok::<_, io::Error>(async move {
            channel
                .send(&Ready {
                    endpoint: Some(format!("127.0.0.1:{}", std::process::id()).into()),
                })
                .map_err(|error| io::Error::other(error.to_string()))?;
            shutdown.notified().await;
            channel.close(ErrorCode::ClosedChannel);

            Ok(())
        })
    })
}
