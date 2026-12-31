use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use greybel_io::{
    Echo, InputFuture, Io, Key, KeyPoll, PrintOptions, Stdin, Stdout, TerminalExtension,
};
use greybel_terminal_extension::{TerminalSize, TransactionResult};

use super::extension_io::ExtensionIo;
use super::snapshot_view::SnapshotView;
use super::stdout_buffer::ManualClock;

#[derive(Default)]
pub struct PrintRecorder {
    pub texts: RefCell<Vec<String>>,
    pub originals: RefCell<Vec<String>>,
    pub transactions: RefCell<Vec<TransactionResult>>,
}

#[derive(Default)]
pub struct KeyQueue {
    pub keys: RefCell<VecDeque<Key>>,
    pub active_keys: RefCell<Vec<Key>>,
}

pub struct TransactionTerminal {
    pub io: Io,
    pub recorder: Rc<PrintRecorder>,
    pub keys: Rc<KeyQueue>,
    pub clock: ManualClock,
}

impl Stdout for PrintRecorder {
    fn print(&self, text: &str, _options: PrintOptions) {
        self.texts.borrow_mut().push(text.to_owned());
    }

    fn clear(&self) {}

    fn print_revision(&self, text: &str, original: &str, _options: PrintOptions) {
        self.texts.borrow_mut().push(text.to_owned());
        self.originals.borrow_mut().push(original.to_owned());
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.transactions.borrow_mut().push(result.clone());
    }
}

impl Stdin for KeyQueue {
    fn read_line(&self, _prompt: &str, _echo: Echo) -> InputFuture<String> {
        Box::pin(async { Ok(String::new()) })
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        let key = self.keys.borrow_mut().pop_front();

        Box::pin(async move { key.ok_or_else(|| std::io::ErrorKind::UnexpectedEof.into()) })
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let key = self.keys.borrow_mut().pop_front();

        Box::pin(async move { Ok(key) })
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let key = self.keys.borrow_mut().pop_front();
        let active_keys = self.active_keys.borrow().clone();

        Box::pin(async move {
            Ok(KeyPoll {
                key,
                presses: key.into_iter().collect(),
                active_keys,
                ..KeyPoll::default()
            })
        })
    }
}

impl TransactionTerminal {
    pub fn new() -> Self {
        let recorder = Rc::new(PrintRecorder::default());
        let keys = Rc::new(KeyQueue::default());
        let clock = ManualClock::default();
        let io = TerminalExtension::attach(
            Io::new(
                Rc::clone(&recorder) as Rc<dyn Stdout>,
                Rc::clone(&keys) as Rc<dyn Stdin>,
            ),
            TerminalSize::new(1000, 600),
            Rc::new(clock.clone()),
        );

        Self {
            io,
            recorder,
            keys,
            clock,
        }
    }

    pub fn print(&self, text: &str) {
        self.io.stdout.print(text, PrintOptions::default());
    }

    pub fn poll_key(&self, key: Key) -> SnapshotView {
        self.keys.keys.borrow_mut().push_back(key);

        SnapshotView::read(&ExtensionIo::read_input(&self.io).expect("snapshots after Hello"))
    }
}
