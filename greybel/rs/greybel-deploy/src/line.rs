use greybel_terminal_extension::{Batch, BatchError, CommandBatch};
use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseWriter};

use crate::schema::Command;

pub struct DeployLine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandBuffer {
    pub command: Command,
    numbers: String,
    strings: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LineError {
    #[error("the deploy script's text has no line")]
    Missing,
    #[error("the deploy script's line: {0}")]
    Batch(#[from] BatchError),
}

impl CommandBuffer {
    #[must_use]
    pub fn new(command: Command) -> Self {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(DeployLine::SCHEMA_MINOR);
        Encode::<Termbase>::encode(&command, &mut writer)
            .expect("every command of this minor encodes");

        Self {
            numbers: writer.values().to_owned(),
            strings: writer.buffer().to_owned(),
            command,
        }
    }

    #[must_use]
    pub fn size(&self) -> usize {
        self.numbers.len() + 1 + self.strings.len()
    }
}

impl DeployLine {
    pub const LAST_PART: char = '-';
    pub const PART: char = '+';
    /// Grey Hack drops network messages over 4 MiB; 2 MiB of UTF-8 remains below 2.9 MB after gzip and base64.
    pub const PART_LIMIT: usize = 2 * 1024 * 1024;
    pub const SCHEMA_MINOR: u16 = 0;

    #[must_use]
    pub fn frame_size(count: usize) -> usize {
        Batch::write(Self::SCHEMA_MINOR, &[0, count as u64], "", "").len()
    }

    #[must_use]
    pub fn write(commands: &[CommandBuffer]) -> String {
        let numbers: Vec<&str> = commands
            .iter()
            .map(|command| command.numbers.as_str())
            .collect();
        let strings: String = commands
            .iter()
            .map(|command| command.strings.as_str())
            .collect();

        Batch::write(
            Self::SCHEMA_MINOR,
            &[0, commands.len() as u64],
            &numbers.join(","),
            &strings,
        )
    }

    #[must_use]
    pub fn encode<T: Encode<Termbase>>(values: &[T]) -> String {
        Batch::encode(Self::SCHEMA_MINOR, values)
    }

    pub fn read<T: Decode<Termbase>>(text: &str) -> Result<Vec<T>, LineError> {
        let line = if Batch::strip(text).is_some() {
            text
        } else {
            CommandBatch::find_prompt_line(text).ok_or(LineError::Missing)?
        };

        Ok(Batch::decode(line, Self::SCHEMA_MINOR)?)
    }

    #[must_use]
    pub fn split(line: &str) -> Vec<String> {
        if line.len() <= Self::PART_LIMIT {
            return vec![line.to_owned()];
        }

        let mut parts = Vec::new();
        let mut remainder = line;

        while !remainder.is_empty() {
            let mut end = remainder.len().min(Self::PART_LIMIT - 1);

            while !remainder.is_char_boundary(end) {
                end -= 1;
            }

            let marker = if end == remainder.len() {
                Self::LAST_PART
            } else {
                Self::PART
            };

            parts.push(format!("{marker}{}", &remainder[..end]));
            remainder = &remainder[end..];
        }

        parts
    }
}
