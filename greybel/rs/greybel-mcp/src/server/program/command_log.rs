use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_terminal_extension::{
    Command, CommandBatch, ImageOffsetReader, Point, TransactionResult, TransactionStatus,
};

#[derive(Debug, Clone, Default)]
pub struct CommandLog {
    line_count: usize,
    utf16_count: usize,
    kind_counts: BTreeMap<&'static str, usize>,
    invalid_count: usize,
    samples: Vec<String>,
    transactions: Vec<String>,
    image_offsets: ImageOffsetReader,
    model_failure_count: usize,
    first_model_failure: Option<String>,
    sequence: u32,
    missing_line_count: u32,
}

impl CommandLog {
    const LIST_LIMIT: usize = 8;
    const SAMPLE_LIMIT: usize = 12;
    pub const SHOW: &str = "show";
    const TRANSACTION_LIMIT: usize = 20;

    pub const fn new() -> Self {
        Self {
            line_count: 0,
            utf16_count: 0,
            kind_counts: BTreeMap::new(),
            invalid_count: 0,
            samples: Vec::new(),
            transactions: Vec::new(),
            image_offsets: ImageOffsetReader::new(),
            model_failure_count: 0,
            first_model_failure: None,
            sequence: 0,
            missing_line_count: 0,
        }
    }

    /// Requests, including `Hello`, don't reach the MCP, so a sequence up to the previous one restarts numbering at 1.
    fn read_sequence(&mut self, line: &str) {
        let Some(sequence) = CommandBatch::read_sequence(line).filter(|sequence| *sequence > 0)
        else {
            return;
        };
        let next = if sequence > self.sequence {
            self.sequence + 1
        } else {
            1
        };

        self.missing_line_count += sequence - next;
        self.sequence = sequence;
    }

    pub fn describe_missing_lines(&self) -> Option<String> {
        match self.missing_line_count {
            0 => None,
            1 => Some(
                "1 terminal-extension line never arrived, e.g. discarded by clear_screen."
                    .to_owned(),
            ),
            count => Some(format!(
                "{count} terminal-extension lines never arrived, e.g. discarded by clear_screen."
            )),
        }
    }

    pub fn count(&self, kind: &str) -> usize {
        self.kind_counts.get(kind).copied().unwrap_or(0)
    }

    pub fn record_text(&mut self, text: &str) {
        for line in text.split('\n') {
            let Some(commands) = CommandBatch::read_commands(line) else {
                continue;
            };

            self.line_count += 1;
            self.utf16_count += line.encode_utf16().count();
            self.read_sequence(line);
            self.image_offsets.start_batch();

            for command in commands {
                match command {
                    Ok(mut command) => {
                        let _ = self.image_offsets.read(&mut command);

                        *self.kind_counts.entry(command.name()).or_default() += 1;

                        if self.samples.len() < Self::SAMPLE_LIMIT {
                            self.samples.push(Self::describe(&command));
                        }
                    }
                    Err(error) => {
                        self.invalid_count += 1;

                        if self.samples.len() < Self::SAMPLE_LIMIT {
                            self.samples.push(format!("invalid: {error}"));
                        }
                    }
                }
            }
        }
    }

    pub fn record_model_failures(&mut self, failures: Vec<String>) {
        self.model_failure_count += failures.len();

        if self.first_model_failure.is_none() {
            self.first_model_failure = failures.into_iter().next();
        }
    }

    pub fn record_transaction(&mut self, result: &TransactionResult) {
        if self.transactions.len() >= Self::TRANSACTION_LIMIT {
            return;
        }

        let status = match result.status {
            TransactionStatus::Success => "applied",
            TransactionStatus::Incomplete => "incomplete",
            TransactionStatus::OverLimit => "over the memory limit",
            TransactionStatus::Abandonment => "abandoned",
        };
        let mut text = format!(
            "transaction {}: {status}, {} commands received",
            result.transaction, result.arrival_count
        );

        if !result.failures.is_empty() {
            let names: Vec<&str> = result
                .failures
                .iter()
                .map(|failure| Command::find_name(failure.kind).unwrap_or("unknown"))
                .collect();
            let _ = write!(text, ", failed: {}", names.join(", "));
        }

        self.transactions.push(text);
    }

    pub fn format(&self) -> String {
        if self.line_count == 0 {
            return "\n\nTerminal-extension commands: none.".to_owned();
        }

        let kinds: Vec<String> = self
            .kind_counts
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
            .collect();
        let mut text = format!(
            "\n\nTerminal-extension commands: {} {} of {} characters; {}.",
            self.line_count,
            if self.line_count == 1 {
                "line"
            } else {
                "lines"
            },
            self.utf16_count,
            kinds.join(", ")
        );

        if self.invalid_count > 0 {
            let _ = write!(
                text,
                " {} {} ended with an invalid encoding.",
                self.invalid_count,
                if self.invalid_count == 1 {
                    "line"
                } else {
                    "lines"
                }
            );
        }

        if let Some(note) = self.describe_missing_lines() {
            let _ = write!(text, " {note}");
        }

        let _ = write!(text, "\nThe first {} commands:", self.samples.len());

        for sample in &self.samples {
            let _ = write!(text, "\n- {sample}");
        }

        if !self.transactions.is_empty() {
            let _ = write!(text, "\nTransactions:");

            for transaction in &self.transactions {
                let _ = write!(text, "\n- {transaction}");
            }
        }

        if let Some(first) = &self.first_model_failure {
            let _ = write!(
                text,
                "\nCommands that failed in the MCP's model of the game's terminal, not in Grey Hack \
                 (`term.state.failure_count` counts Grey Hack's): {}, first: {first}",
                self.model_failure_count
            );
        }

        text
    }

    fn describe_pivot(has_pivot: bool, pivot: Point) -> String {
        if has_pivot {
            format!(" pivot=[{}, {}]", pivot.x, pivot.y)
        } else {
            String::new()
        }
    }

    fn describe(command: &Command) -> String {
        let list = |items: &[String]| {
            if items.len() > Self::LIST_LIMIT {
                format!("<{} items>", items.len())
            } else {
                format!("[{}]", items.join(", "))
            }
        };
        let numbers =
            |values: &[u16]| list(&values.iter().map(ToString::to_string).collect::<Vec<_>>());
        let fields = match command {
            Command::Palette { first, colors } => format!(
                "first={first} colors={}",
                list(
                    &colors
                        .iter()
                        .map(|color| format!("{color:08x}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::Frame { image, pixels } => {
                format!("image={image} pixels={}", numbers(pixels))
            }
            Command::Patch {
                image,
                area,
                pixels,
            } => format!("image={image} area={area:?} pixels={}", numbers(pixels)),
            Command::Image {
                image,
                width,
                height,
                has_pivot,
                pivot,
                pixels,
            } => format!(
                "image={image} width={width} height={height}{} pixels={}",
                Self::describe_pivot(*has_pivot, *pivot),
                numbers(pixels)
            ),
            Command::ColumnBatch {
                image,
                source,
                columns,
            } => format!(
                "image={image} source={source} columns={}",
                list(
                    &columns
                        .iter()
                        .map(|column| format!("{column:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::SpanBatch {
                image,
                source,
                spans,
            } => format!(
                "image={image} source={source} spans={}",
                list(
                    &spans
                        .iter()
                        .map(|span| format!("{span:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            Command::Tilemap {
                object,
                image,
                tile_width,
                tile_height,
                columns,
                rows,
                tiles,
                ..
            } => format!(
                "object={object} image={image} tile_width={tile_width} tile_height={tile_height} columns={columns} rows={rows} tiles={}",
                numbers(tiles)
            ),
            Command::SetTiles {
                object,
                area,
                tiles,
            } => format!("object={object} area={area:?} tiles={}", numbers(tiles)),
            Command::LineBatch { image, lines } => format!(
                "image={image} lines={}",
                list(
                    &lines
                        .iter()
                        .map(|line| format!("{line:?}"))
                        .collect::<Vec<_>>()
                )
            ),
            command => format!("{command:?}")
                .split_once(" { ")
                .and_then(|(_, fields)| fields.strip_suffix(" }"))
                .unwrap_or_default()
                .to_owned(),
        };

        format!("{} {fields}", command.name())
    }
}
