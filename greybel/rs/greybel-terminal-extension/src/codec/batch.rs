use typecast_core::{Decode, Encode};
use typecast_termbase::{Termbase, TermbaseReader, TermbaseWriter};

/// Termbase line format: `ESC ] gb ;`, a comma-separated decimal header beginning with the schema minor, `|`,
/// numbers, `|`, strings, then BEL. Subsequent header fields depend on the line type.
pub struct Batch;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    #[error("the line isn't a header, numbers and strings separated by `|`")]
    Separator,
    #[error("the header {header:?} isn't {layout}")]
    Header {
        header: String,
        layout: &'static str,
    },
    #[error("a header with compression {compression} has {count} numbers")]
    HeaderLength { compression: u64, count: usize },
    #[error("the header names {header} commands; the compressed batch has {batch}")]
    CommandCount { header: u64, batch: usize },
    #[error("a response line carries 1 response, not {0}")]
    ResponseCount(u64),
    #[error("a compressed batch has no numbers after its header")]
    DeflateValues,
    #[error("the line isn't valid termbase text: {0}")]
    Encoding(String),
    #[error("{message}")]
    Field {
        command: Option<&'static str>,
        message: String,
    },
    #[error("compression {0} isn't 0 (none), 1 (packed images) or 2 (DEFLATE)")]
    Compression(u64),
    #[error("the compressed batch isn't valid DEFLATE data")]
    Deflate,
    #[error("the compressed batch inflates to more than {0} bytes")]
    InflationLimit(usize),
    #[error("the compressed batch isn't valid binary data: {0}")]
    Binary(String),
    #[error("the line is written with minor {minor}; this reader reads up to {newest}")]
    Minor { minor: u64, newest: u16 },
    #[error(
        "the line is written with terminal-extension 1.{minor}; this terminal reads up to 1.{newest}"
    )]
    ExtensionMinor { minor: u64, newest: u16 },
}

impl BatchError {
    #[must_use]
    pub const fn command(&self) -> Option<&'static str> {
        match self {
            Self::Field { command, .. } => *command,
            _ => None,
        }
    }
}

impl Batch {
    pub const LAYOUT: &str = "the minor, the compression and a count";
    pub const PREFIX: &str = "\u{1b}]gb;";
    const SEPARATOR: char = '|';
    pub const SUFFIX: char = '\u{7}';

    #[must_use]
    pub fn encode<T: Encode<Termbase>>(minor: u16, values: &[T]) -> String {
        let mut writer = TermbaseWriter::new();

        writer.set_minor(minor);

        for value in values {
            value
                .encode(&mut writer)
                .expect("every value of this minor encodes");
        }

        Self::write(
            minor,
            &[0, values.len() as u64],
            writer.values(),
            writer.buffer(),
        )
    }

    pub fn decode<T: Decode<Termbase>>(line: &str, newest: u16) -> Result<Vec<T>, BatchError> {
        let body = Self::strip(line).ok_or(BatchError::Separator)?;
        let (header, mut reader) = Self::open(body, newest, Self::LAYOUT)?;
        let [0, count] = header[..] else {
            return Err(BatchError::Header {
                header: Self::header(body).to_owned(),
                layout: Self::LAYOUT,
            });
        };
        let mut values = Vec::new();

        for _ in 0..count {
            values.push(
                T::decode(&mut reader).map_err(|error| BatchError::Encoding(error.to_string()))?,
            );
        }

        reader
            .verify_end()
            .map_err(|error| BatchError::Encoding(error.to_string()))?;

        Ok(values)
    }

    #[must_use]
    pub fn write(minor: u16, header: &[u64], numbers: &str, strings: &str) -> String {
        let mut line = String::with_capacity(numbers.len() + strings.len() + 16);

        line.push_str(Self::PREFIX);
        line.push_str(&minor.to_string());

        for number in header {
            line.push(',');
            line.push_str(&number.to_string());
        }

        line.push(Self::SEPARATOR);
        line.push_str(numbers);
        line.push(Self::SEPARATOR);
        line.push_str(strings);
        line.push(Self::SUFFIX);

        line
    }

    pub fn open<'a>(
        body: &'a str,
        newest: u16,
        layout: &'static str,
    ) -> Result<(Vec<u64>, TermbaseReader<'a>), BatchError> {
        let (header, tail) = body
            .split_once(Self::SEPARATOR)
            .ok_or(BatchError::Separator)?;
        let (numbers, strings) = tail
            .split_once(Self::SEPARATOR)
            .ok_or(BatchError::Separator)?;
        let mut parts = Self::read_header(header)
            .filter(|parts| parts.len() > 1)
            .ok_or_else(|| BatchError::Header {
                header: header.to_owned(),
                layout,
            })?;
        let minor = parts.remove(0);

        if minor > u64::from(newest) {
            return Err(BatchError::Minor { minor, newest });
        }

        let reader = TermbaseReader::new(numbers, strings)
            .with_minor(u16::try_from(minor).unwrap_or(newest));

        Ok((parts, reader))
    }

    #[must_use]
    pub fn read_header(header: &str) -> Option<Vec<u64>> {
        header
            .split(',')
            .map(|value| {
                value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| value.parse().ok())
                    .flatten()
            })
            .collect()
    }

    #[must_use]
    pub fn strip(line: &str) -> Option<&str> {
        line.strip_prefix(Self::PREFIX)?.strip_suffix(Self::SUFFIX)
    }

    #[must_use]
    pub fn header(body: &str) -> &str {
        body.split_once(Self::SEPARATOR)
            .map_or(body, |(header, _)| header)
    }
}
