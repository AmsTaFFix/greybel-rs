use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use greybel_io::{InputFuture, Io, NullIo, TerminalExtension};
use greybel_terminal_extension::{Command, CommandBatch, Response, TerminalSize};

use super::stdout_buffer::ManualClock;

pub struct ExtensionIo;

impl ExtensionIo {
    pub fn create() -> Io {
        TerminalExtension::attach(
            Io::new(Rc::new(NullIo), Rc::new(NullIo)),
            TerminalSize::new(1000, 600),
            Rc::new(ManualClock::default()),
        )
    }

    pub fn send_request(io: &Io, commands: &[Command]) -> Option<String> {
        io.stdin.respond_to_prompt(&CommandBatch::write_prompt(
            &CommandBatch::write_commands(commands),
            "Press any key",
        ))
    }

    pub fn read_response(line: &str) -> Response {
        CommandBatch::read_response(line)
            .expect("a response line")
            .expect("a valid response")
    }

    pub fn read_input(io: &Io) -> Option<String> {
        io.stdin.read_snapshot().map(Self::resolve)
    }

    pub fn resolve<T>(mut future: InputFuture<T>) -> T {
        let mut context = Context::from_waker(Waker::noop());

        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => value.expect("an input"),
            Poll::Pending => panic!("the test input is ready at once"),
        }
    }
}
