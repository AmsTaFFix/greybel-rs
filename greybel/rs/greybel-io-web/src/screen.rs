use std::borrow::Cow;

use duplex_channel::Channel;
use duplex_transport::Driver;
use greybel_io::{Output, Screen, TerminalUpdate};
use greybel_terminal_extension::{TransactionResult, TransactionStatus};

use crate::protocol::client::{OutputBatch, OutputLimit, Program, TransactionEnd};

pub struct PageScreen<D: Driver> {
    channel: Channel<Program, D>,
}

impl<D: Driver> PageScreen<D> {
    #[must_use]
    pub fn new(channel: &Channel<Program, D>) -> Self {
        Self {
            channel: channel.clone(),
        }
    }
}

impl<D: Driver> Screen for PageScreen<D> {
    fn show(&self, batch: &[Output]) {
        self.show_batch(batch, Some(&TerminalUpdate::default()));
    }

    fn show_batch(&self, batch: &[Output], update: Option<&TerminalUpdate>) {
        let _ = self.channel.send(&OutputBatch {
            entries: Cow::Borrowed(batch),
            update: update.cloned(),
        });
    }

    fn report_output_limit(&self, discarded_units: usize) {
        let _ = self.channel.send(&OutputLimit {
            excess_units: discarded_units as u64,
        });
    }

    fn report_transaction(&self, result: &TransactionResult) {
        let status = match result.status {
            TransactionStatus::Success => "Success",
            TransactionStatus::Incomplete => "Incomplete",
            TransactionStatus::OverLimit => "OverLimit",
            TransactionStatus::Abandonment => "Abandonment",
        };
        let _ = self.channel.send(&TransactionEnd {
            transaction: result.transaction,
            status: Cow::Borrowed(status),
            arrival_count: result.arrival_count,
            failures: Cow::Owned(result.failures.iter().map(|failure| failure.kind).collect()),
        });
    }
}
