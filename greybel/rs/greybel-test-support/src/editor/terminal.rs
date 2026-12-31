use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use duplex_channel::Channel;
use duplex_transport::Driver;
use greybel_io::{GameFrame, Key, Output, ReadFailure};
use greybel_io_web::protocol::provider::{OutputBatch, Page, ReadKey, ReadLine};

use crate::editor::io::PrintLog;

#[derive(Default)]
pub struct TerminalRecorder {
    pub batches: RefCell<Vec<Vec<Output>>>,
    /// The interpreter work each batch reports, in microseconds.
    pub work: RefCell<Vec<Option<u64>>>,
    pub game_frames: RefCell<Vec<GameFrame>>,
    pub print_log: PrintLog,
    pub lines: RefCell<VecDeque<String>>,
    pub keys: RefCell<VecDeque<Key>>,
}

impl TerminalRecorder {
    pub fn serve<D: Driver>(channel: &Channel<Page, D>) -> Rc<Self> {
        let terminal = Rc::new(Self::default());

        channel.subscribe::<OutputBatch>({
            let terminal = Rc::clone(&terminal);

            move |batch, _next| {
                let batch = batch.into_owned();

                let update = batch.update;

                terminal
                    .work
                    .borrow_mut()
                    .push(update.as_ref().and_then(|update| update.work_microseconds));

                if let Some(game_frame) = update.and_then(|update| update.game_frame) {
                    terminal.game_frames.borrow_mut().push(game_frame);
                }

                let entries = batch.entries.into_owned();

                for entry in &entries {
                    if let Output::Print { text, .. } = entry {
                        terminal.print_log.borrow_mut().push(text.clone());
                    }
                }

                terminal.batches.borrow_mut().push(entries);
            }
        });
        channel.handle({
            let terminal = Rc::clone(&terminal);

            move |_: ReadLine<'static>, response, _next| match terminal
                .lines
                .borrow_mut()
                .pop_front()
            {
                Some(line) => response.respond(line),
                None => response.fail(ReadFailure::Cancellation),
            }
        });
        channel.handle({
            let terminal = Rc::clone(&terminal);

            move |_: ReadKey<'static>, response, _next| match terminal.keys.borrow_mut().pop_front()
            {
                Some(key) => response.respond(key),
                None => response.fail(ReadFailure::Cancellation),
            }
        });

        terminal
    }
}
