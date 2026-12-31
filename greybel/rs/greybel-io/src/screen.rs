use greybel_terminal_extension::TransactionResult;

use crate::schema::{Output, TerminalUpdate};

pub trait Screen {
    fn show(&self, batch: &[Output]);

    /// `update` is absent when a later batch ends the terminal update that `batch` belongs to.
    fn show_batch(&self, batch: &[Output], _update: Option<&TerminalUpdate>) {
        self.show(batch);
    }

    fn report_output_limit(&self, _discarded_units: usize) {}

    fn report_transaction(&self, _result: &TransactionResult) {}
}
