use std::cell::RefCell;
use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_interpreter::{PrintOptions, Stdout};

use super::super::TerminalOutput;

#[derive(Default)]
pub struct SentTexts(pub RefCell<Vec<String>>, pub RefCell<Vec<usize>>);

impl Stdout for SentTexts {
    fn print(&self, text: &str, _options: PrintOptions) {
        self.0.borrow_mut().push(text.to_owned());
    }

    fn clear(&self) {}

    fn report_output_limit(&self, excess_units: usize) {
        self.1.borrow_mut().push(excess_units);
    }
}

pub fn create_output() -> (TerminalOutput, Rc<SentTexts>, ManualClock) {
    let sent = Rc::new(SentTexts::default());
    let clock = ManualClock::new();
    let output = TerminalOutput::new(Rc::clone(&sent) as Rc<dyn Stdout>, Rc::new(clock.clone()));

    (output, sent, clock)
}
