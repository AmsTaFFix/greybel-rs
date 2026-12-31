use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use greybel_lsp::types::ErrorCodes;
use greybel_lsp::{InputMonitor, Message, Response, ResponseError, Server};

use crate::transport::{MessageReader, MessageWriter};

/// Reads on a separate thread so cancellations arrive during request processing.
pub struct Driver<W> {
    server: Server,
    input: Receiver<io::Result<Option<Message>>>,
    writer: MessageWriter<W>,
}

impl<W: Write> Driver<W> {
    const END_OF_INPUT_EXIT_CODE: i32 = 1;

    pub fn new<R: BufRead + Send + 'static>(reader: R, writer: W) -> Self {
        let server = Server::with_local_files();

        Self {
            input: Self::spawn_reader(MessageReader::new(reader), server.input_monitor()),
            server,
            writer: MessageWriter::new(writer),
        }
    }

    pub fn run(&mut self) -> io::Result<i32> {
        loop {
            if !self.server.has_queued_messages() {
                match self.input.recv() {
                    Ok(Ok(Some(message))) => self.server.push(message),
                    Ok(Ok(None)) | Err(_) => return Ok(Self::END_OF_INPUT_EXIT_CODE),
                    Ok(Err(error)) => return Err(error),
                }
            }

            loop {
                match self.input.try_recv() {
                    Ok(Ok(Some(message))) => self.server.push(message),
                    Ok(Err(error)) => return Err(error),
                    Ok(Ok(None)) | Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }

            for output in self.process() {
                self.writer.write(&output)?;
            }

            if let Some(code) = self.server.exit_code() {
                return Ok(code);
            }
        }
    }

    fn spawn_reader<R: BufRead + Send + 'static>(
        mut reader: MessageReader<R>,
        monitor: InputMonitor,
    ) -> Receiver<io::Result<Option<Message>>> {
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            loop {
                let message = reader.read();
                let is_last = !matches!(message, Ok(Some(_)));

                if let Ok(Some(message)) = &message {
                    monitor.observe(message);
                }

                if sender.send(message).is_err() || is_last {
                    return;
                }
            }
        });

        receiver
    }

    fn process(&mut self) -> Vec<Message> {
        let id = self.server.front_request_id().cloned();
        let server = &mut self.server;

        match panic::catch_unwind(AssertUnwindSafe(|| server.process())) {
            Ok(output) => output,
            Err(panic) => {
                let reason = panic
                    .downcast_ref::<&str>()
                    .map(|reason| (*reason).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_default();

                eprintln!("greybel-lsp: a message failed: {reason}");

                id.map(|id| {
                    Message::Response(Response::from_error(
                        Some(id),
                        ResponseError::new(ErrorCodes::InternalError, reason),
                    ))
                })
                .into_iter()
                .collect()
            }
        }
    }
}
