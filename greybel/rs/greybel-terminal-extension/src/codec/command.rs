use std::borrow::Cow;
use std::fmt::Display;

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
use typecast_binary::{Binary, BinaryReader, BinaryWriter};
use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseReader, TermbaseWriter};

use super::batch::{Batch, BatchError};
use super::image_batch::ImageBatchReader;
use crate::{Command, CommandError, Response, SceneModel};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandBatch {
    sequence: u32,
    compression: Compression,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Compression {
    /// Codec value 0: uncompressed termbase numbers and strings.
    #[default]
    None,
    /// Codec value 2: binary commands compressed as raw DEFLATE (RFC 1951) at level 0 to 9, packed 15 bits per
    /// termbase unit. The header adds the compressed byte count; termbase numbers are empty.
    Deflate { level: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header {
    compression: u64,
    count: u64,
    byte_count: Option<u64>,
}

impl Compression {
    const DEFLATE: u64 = 2;
    /// Decode-only.
    const IMAGE_BATCH: u64 = 1;
    const MAX_LEVEL: u8 = 9;
    const NONE: u64 = 0;
}

impl Header {
    fn create_error(&self, numbers: usize) -> BatchError {
        match self.compression {
            Compression::NONE => BatchError::HeaderLength {
                compression: self.compression,
                count: numbers,
            },
            Compression::IMAGE_BATCH | Compression::DEFLATE => BatchError::HeaderLength {
                compression: self.compression,
                count: numbers + 1,
            },
            compression => BatchError::Compression(compression),
        }
    }
}

impl CommandBatch {
    const COMMAND_NUMBERS: usize = 4;
    /// Limits decompression memory to the scene memory limit.
    const INFLATED_LIMIT: usize = SceneModel::MEMORY_LIMIT;
    pub const LAYOUT: &str = "the minor, the sequence number, the compression and a count";
    pub const MINOR: u16 = 0;
    pub const PROMPT_END: &str = "</size>";
    /// Vanilla terminals hide the request between these tags by rendering it at size 0.
    pub const PROMPT_START: &str = "<size=0>";
    const RESPONSE_NUMBERS: usize = 3;
    pub const VERSION: u32 = 1;

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `Hello` starts numbering at 1; 0 disables sequence checks.
    #[must_use]
    pub fn with_sequence(mut self, sequence: u32) -> Self {
        self.sequence = sequence;

        self
    }

    #[must_use]
    pub fn with_compression(mut self, compression: Compression) -> Self {
        if let Compression::Deflate { level } = compression {
            assert!(
                level <= Compression::MAX_LEVEL,
                "DEFLATE levels are 0 to 9, not {level}"
            );
        }

        self.compression = compression;

        self
    }

    #[must_use]
    pub fn write(&self, commands: &[Command]) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(Self::MINOR);

        match self.compression {
            Compression::None => {
                for command in commands {
                    Encode::<Termbase>::encode(command, &mut writer)
                        .expect("every command of this minor encodes");
                }

                Self::finish(
                    &[
                        u64::from(self.sequence),
                        Compression::NONE,
                        commands.len() as u64,
                    ],
                    &writer,
                )
            }
            Compression::Deflate { level } => {
                let mut binary = BinaryWriter::new();

                binary.set_minor(Self::MINOR);
                Encode::<Binary>::encode(commands, &mut binary)
                    .expect("every command of this minor encodes");

                let deflate_stream = compress_to_vec(&binary.into_bytes(), level);

                writer.write_packed_bytes(&deflate_stream);

                Self::finish(
                    &[
                        u64::from(self.sequence),
                        Compression::DEFLATE,
                        commands.len() as u64,
                        deflate_stream.len() as u64,
                    ],
                    &writer,
                )
            }
        }
    }

    #[must_use]
    pub fn is_line(line: &str) -> bool {
        Batch::strip(line).is_some()
    }

    #[must_use]
    pub fn find_prompt_line(prompt: &str) -> Option<&str> {
        let start = prompt.find(Batch::PREFIX)?;
        let end = start + prompt[start..].find(Batch::SUFFIX)?;

        Some(&prompt[start..=end])
    }

    #[must_use]
    pub fn remove_prompt_line(prompt: &str) -> Cow<'_, str> {
        let Some(line) = Self::find_prompt_line(prompt) else {
            return Cow::Borrowed(prompt);
        };
        let request = format!("{}{line}{}", Self::PROMPT_START, Self::PROMPT_END);

        Cow::Owned(prompt.replacen(&request, "", 1))
    }

    #[must_use]
    pub fn write_prompt(line: &str, text: &str) -> String {
        format!("{}{line}{}{text}", Self::PROMPT_START, Self::PROMPT_END)
    }

    #[must_use]
    pub fn write_commands(commands: &[Command]) -> String {
        Self::new().write(commands)
    }

    /// Stops decoding after the first command error.
    #[must_use]
    pub fn read_commands(line: &str) -> Option<Vec<Result<Command, BatchError>>> {
        Self::read_commands_up_to(line, Self::MINOR)
    }

    /// As [`Self::read_commands`], for a terminal that reads lines up to minor `newest`.
    #[must_use]
    pub fn read_commands_up_to(
        line: &str,
        newest: u16,
    ) -> Option<Vec<Result<Command, BatchError>>> {
        let body = Batch::strip(line)?;

        Some(match Self::open_commands(body, newest) {
            Ok((header, reader)) => match header {
                Header {
                    compression: Compression::NONE,
                    count,
                    byte_count: None,
                } => Self::read_termbase_commands(count, reader),
                Header {
                    compression: Compression::IMAGE_BATCH,
                    count,
                    byte_count: Some(byte_count),
                } => Self::inflate(byte_count, reader).map_or_else(
                    |error| vec![Err(error)],
                    |bytes| Self::read_image_batch(count, &bytes),
                ),
                Header {
                    compression: Compression::DEFLATE,
                    count,
                    byte_count: Some(byte_count),
                } => {
                    let minor = reader.minor();

                    Self::inflate(byte_count, reader).map_or_else(
                        |error| vec![Err(error)],
                        |bytes| Self::read_binary_commands(count, &bytes, minor),
                    )
                }
                header => vec![Err(header.create_error(Self::COMMAND_NUMBERS))],
            },
            Err(error) => vec![Err(error)],
        })
    }

    #[must_use]
    pub fn write_response(response: &Response) -> String {
        Self::write_response_at(response, Self::MINOR)
    }

    /// The response at the program's minor `minor`; an `Error` naming the item when that minor lacks part of it.
    #[must_use]
    pub fn write_response_at(response: &Response, minor: u16) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(minor);

        if let Err(error) = Encode::<Termbase>::encode(response, &mut writer) {
            writer = TermbaseWriter::new();
            writer.set_minor(minor);
            Encode::<Termbase>::encode(
                &Response::Error {
                    message: format!("terminal extension: {error}"),
                },
                &mut writer,
            )
            .expect("every minor has `Response.Error`");
        }

        Batch::write(
            minor,
            &[Compression::NONE, 1],
            writer.values(),
            writer.buffer(),
        )
    }

    #[must_use]
    pub fn read_minor(line: &str) -> Option<u16> {
        let header = Batch::header(Batch::strip(line)?);
        let minor = header.split(',').next()?;

        minor
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| minor.parse().ok())
            .flatten()
    }

    #[must_use]
    pub fn read_sequence(line: &str) -> Option<u32> {
        let numbers = Batch::read_header(Batch::header(Batch::strip(line)?))?;

        match numbers[..] {
            [_, sequence, _, _] | [_, sequence, _, _, _] => u32::try_from(sequence).ok(),
            _ => None,
        }
    }

    #[must_use]
    pub fn read_response(line: &str) -> Option<Result<Response, BatchError>> {
        let body = Batch::strip(line)?;

        Some(Self::open_response(body).and_then(|(header, mut reader)| {
            if header.compression != Compression::NONE {
                return Err(BatchError::Compression(header.compression));
            }

            if header.byte_count.is_some() {
                return Err(header.create_error(Self::RESPONSE_NUMBERS));
            }

            if header.count != 1 {
                return Err(BatchError::ResponseCount(header.count));
            }

            let response = <Response as Decode<Termbase>>::decode(&mut reader)
                .map_err(Self::create_encoding_error)?;

            reader.verify_end().map_err(Self::create_encoding_error)?;

            Ok(response)
        }))
    }

    #[must_use]
    pub fn describe_failure(
        index: usize,
        command: Option<&Command>,
        error: &CommandError,
    ) -> String {
        Self::describe(index, command.map(Command::name), error)
    }

    #[must_use]
    pub fn describe_read_failure(index: usize, error: &BatchError) -> String {
        Self::describe(index, error.command(), error)
    }

    fn describe(index: usize, name: Option<&str>, error: &dyn Display) -> String {
        match name {
            Some(name) => format!("terminal extension: command {index} ({name}): {error}"),
            None => format!("terminal extension: command {index}: {error}"),
        }
    }

    fn read_termbase_commands(
        count: u64,
        mut reader: TermbaseReader<'_>,
    ) -> Vec<Result<Command, BatchError>> {
        let capacity = usize::try_from(count).map_or(0, |count| count.min(reader.unread_values()));
        let mut commands = Vec::with_capacity(capacity);

        for _ in 0..count {
            match <Command as Decode<Termbase>>::decode(&mut reader) {
                Ok(command) => commands.push(Ok(command)),
                Err(error) => {
                    commands.push(Err(Self::create_encoding_error(error)));

                    return commands;
                }
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(Self::create_encoding_error(error)));
        }

        commands
    }

    fn inflate(byte_count: u64, mut reader: TermbaseReader<'_>) -> Result<Vec<u8>, BatchError> {
        if reader.unread_values() > 0 {
            return Err(BatchError::DeflateValues);
        }

        let deflate_stream = usize::try_from(byte_count)
            .map_err(|_| {
                typecast_termbase::Error::Decode(typecast_termbase::DecodeFailure::IntegerOverflow)
            })
            .and_then(|count| reader.read_packed_bytes(count))
            .and_then(|bytes| reader.verify_end().map(|()| bytes))
            .map_err(Self::create_encoding_error)?;

        decompress_to_vec_with_limit(&deflate_stream, Self::INFLATED_LIMIT).map_err(|error| {
            if error.status == TINFLStatus::HasMoreOutput {
                BatchError::InflationLimit(Self::INFLATED_LIMIT)
            } else {
                BatchError::Deflate
            }
        })
    }

    fn read_image_batch(count: u64, bytes: &[u8]) -> Vec<Result<Command, BatchError>> {
        let mut reader = ImageBatchReader::new(bytes);
        let batch_count = match reader.read_length() {
            Ok(batch_count) => batch_count,
            Err(error) => return vec![Err(error)],
        };

        if u64::try_from(batch_count).ok() != Some(count) {
            return vec![Err(BatchError::CommandCount {
                header: count,
                batch: batch_count,
            })];
        }

        let mut commands = Vec::with_capacity(batch_count.min(reader.unread_len()));

        for _ in 0..batch_count {
            let command = reader.read_image();
            let is_failure = command.is_err();

            commands.push(command);

            if is_failure {
                return commands;
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(error));
        }

        commands
    }

    fn read_binary_commands(
        count: u64,
        bytes: &[u8],
        minor: u16,
    ) -> Vec<Result<Command, BatchError>> {
        let mut reader = BinaryReader::new(bytes).with_minor(minor);
        let batch_count = match reader.read_length() {
            Ok(batch_count) => batch_count,
            Err(error) => return vec![Err(Self::create_binary_error(error))],
        };

        if u64::try_from(batch_count).ok() != Some(count) {
            return vec![Err(BatchError::CommandCount {
                header: count,
                batch: batch_count,
            })];
        }

        let count = batch_count;
        let mut commands = Vec::with_capacity(count.min(reader.unread_len()));

        for _ in 0..count {
            match <Command as Decode<Binary>>::decode(&mut reader) {
                Ok(command) => commands.push(Ok(command)),
                Err(error) => {
                    commands.push(Err(Self::create_binary_error(error)));

                    return commands;
                }
            }
        }

        if let Err(error) = reader.verify_end() {
            commands.push(Err(Self::create_binary_error(error)));
        }

        commands
    }

    fn finish(header: &[u64], writer: &TermbaseWriter) -> String {
        Batch::write(Self::MINOR, header, writer.values(), writer.buffer())
    }

    fn open_commands(body: &str, newest: u16) -> Result<(Header, TermbaseReader<'_>), BatchError> {
        let (numbers, reader) = Self::open(body, newest, Self::LAYOUT)?;
        let (sequence, header) = match numbers[..] {
            [sequence, compression, count] => (
                sequence,
                Header {
                    compression,
                    count,
                    byte_count: None,
                },
            ),
            [sequence, compression, count, byte_count] => (
                sequence,
                Header {
                    compression,
                    count,
                    byte_count: Some(byte_count),
                },
            ),
            _ => return Err(Self::create_header_error(body, Self::LAYOUT)),
        };

        if u32::try_from(sequence).is_err() {
            return Err(Self::create_header_error(body, Self::LAYOUT));
        }

        Ok((header, reader))
    }

    fn open_response(body: &str) -> Result<(Header, TermbaseReader<'_>), BatchError> {
        let (numbers, reader) = Self::open(body, Self::MINOR, Batch::LAYOUT)?;
        let header = match numbers[..] {
            [compression, count] => Header {
                compression,
                count,
                byte_count: None,
            },
            [compression, count, byte_count] => Header {
                compression,
                count,
                byte_count: Some(byte_count),
            },
            _ => return Err(Self::create_header_error(body, Batch::LAYOUT)),
        };

        Ok((header, reader))
    }

    fn open<'a>(
        body: &'a str,
        newest: u16,
        layout: &'static str,
    ) -> Result<(Vec<u64>, TermbaseReader<'a>), BatchError> {
        Batch::open(body, newest, layout).map_err(|error| match error {
            BatchError::Minor { minor, newest } => BatchError::ExtensionMinor { minor, newest },
            error => error,
        })
    }

    fn create_header_error(body: &str, layout: &'static str) -> BatchError {
        BatchError::Header {
            header: Batch::header(body).to_owned(),
            layout,
        }
    }

    fn create_encoding_error(error: typecast_termbase::Error) -> BatchError {
        match error {
            typecast_termbase::Error::Decode(failure) => BatchError::Encoding(failure.to_string()),
            typecast_termbase::Error::Field(failure) => BatchError::Field {
                command: failure.variant.and_then(Command::find_name),
                message: failure.message,
            },
            error => BatchError::Encoding(error.to_string()),
        }
    }

    fn create_binary_error(error: typecast_binary::Error) -> BatchError {
        BatchError::Binary(match error {
            typecast_binary::Error::Decode(failure) => failure.to_string(),
            error => error.to_string(),
        })
    }
}
