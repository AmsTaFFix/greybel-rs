use greybel_terminal_extension::{CommandBatch, Response, TerminalKey};

#[derive(Debug, PartialEq, Eq)]
pub struct SnapshotView {
    pub sections: Vec<&'static str>,
    pub presses: Vec<String>,
    pub active_keys: Vec<String>,
    pub failures: Vec<u32>,
    pub transactions: Vec<u32>,
}

impl SnapshotView {
    pub fn read(line: &str) -> Self {
        let to_text = |key: u16| TerminalKey(key).to_text().expect("a key code");

        let Some(Ok(Response::Snapshot {
            terminal,
            input,
            stats,
            ..
        })) = CommandBatch::read_response(line)
        else {
            panic!("no snapshot: {line:?}");
        };
        let sections = [
            ("terminal", terminal.is_some()),
            ("input", input.is_some()),
            ("stats", stats.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, is_present)| is_present.then_some(name))
        .collect();
        let (presses, active_keys) = input.map_or_else(Default::default, |input| {
            (
                input
                    .key_history
                    .presses
                    .iter()
                    .map(|press| to_text(press.key))
                    .collect(),
                input.active_keys.into_iter().map(to_text).collect(),
            )
        });
        let (failures, transactions) = stats.map_or_else(Default::default, |stats| {
            (
                stats
                    .failures
                    .failures
                    .iter()
                    .map(|failure| failure.kind)
                    .collect(),
                stats
                    .transactions
                    .results
                    .iter()
                    .map(|result| result.transaction)
                    .collect(),
            )
        });

        Self {
            sections,
            presses,
            active_keys,
            failures,
            transactions,
        }
    }
}
