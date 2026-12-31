//! Little-endian `BNDL` version 1: a file-name/size table followed by deflate streams.

use std::io::{Read, Write};
use std::ops::Range;
use std::sync::OnceLock;

const MAX_PREALLOCATED_ENTRIES: usize = 4096;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

#[cfg(feature = "fingerprint")]
mod fingerprint;

#[cfg(feature = "fingerprint")]
pub use fingerprint::Fingerprint;

const MAGIC: &[u8; 4] = b"BNDL";
const VERSION: u8 = 1;

#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error("not a bundle: no BNDL magic")]
    Magic,
    #[error("bundle version {0}, only 1 is read")]
    Version(u8),
    #[error("the bundle ends inside its {0}")]
    Incomplete(&'static str),
    #[error("a file name is not UTF-8")]
    Name,
}

#[derive(Debug)]
pub struct Bundle {
    bytes: &'static [u8],
    entries: Vec<Entry>,
}

#[derive(Debug)]
struct Entry {
    name: &'static str,
    size: usize,
    stream: Range<usize>,
    contents: OnceLock<Box<[u8]>>,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize, section: &'static str) -> Result<&'a [u8], BundleError> {
        let end = self
            .position
            .checked_add(count)
            .ok_or(BundleError::Incomplete(section))?;
        let slice = self
            .bytes
            .get(self.position..end)
            .ok_or(BundleError::Incomplete(section))?;

        self.position = end;

        Ok(slice)
    }

    fn read_u16(&mut self, section: &'static str) -> Result<usize, BundleError> {
        let bytes = self.take(2, section)?;

        Ok(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
    }

    fn read_u32(&mut self, section: &'static str) -> Result<usize, BundleError> {
        let bytes = self.take(4, section)?;
        let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);

        usize::try_from(value).map_err(|_| BundleError::Incomplete(section))
    }
}

impl Bundle {
    pub fn read(bytes: &'static [u8]) -> Result<Self, BundleError> {
        let mut cursor = Cursor { bytes, position: 0 };

        if cursor.take(4, "magic")? != MAGIC {
            return Err(BundleError::Magic);
        }

        let version = cursor.take(1, "version")?[0];

        if version != VERSION {
            return Err(BundleError::Version(version));
        }

        let count = cursor.read_u32("file count")?;
        let mut table = Vec::with_capacity(count.min(MAX_PREALLOCATED_ENTRIES));

        for _ in 0..count {
            let length = cursor.read_u16("table")?;
            let name = std::str::from_utf8(cursor.take(length, "table")?)
                .map_err(|_| BundleError::Name)?;
            let size = cursor.read_u32("table")?;
            let stream_size = cursor.read_u32("table")?;

            table.push((name, size, stream_size));
        }

        let mut entries = Vec::with_capacity(table.len());

        for (name, size, stream_size) in table {
            let start = cursor.position;

            cursor.take(stream_size, "contents")?;
            entries.push(Entry {
                name,
                size,
                stream: start..cursor.position,
                contents: OnceLock::new(),
            });
        }

        Ok(Self { bytes, entries })
    }

    #[must_use]
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        let entry = self.entry(name)?;

        Some(
            entry
                .contents
                .get_or_init(|| self.inflate(entry).into_boxed_slice()),
        )
    }

    #[must_use]
    pub fn unpack(&self, name: &str) -> Option<Vec<u8>> {
        let entry = self.entry(name)?;

        Some(match entry.contents.get() {
            Some(contents) => contents.to_vec(),
            None => self.inflate(entry),
        })
    }

    #[must_use]
    pub fn unpack_text(&self, name: &str) -> Option<String> {
        self.unpack(name).map(|contents| {
            String::from_utf8(contents).unwrap_or_else(|error| panic!("{name}: not UTF-8: {error}"))
        })
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    fn inflate(&self, entry: &Entry) -> Vec<u8> {
        let mut contents = Vec::with_capacity(entry.size);

        DeflateDecoder::new(&self.bytes[entry.stream.clone()])
            .read_to_end(&mut contents)
            .unwrap_or_else(|error| panic!("{}: broken deflate stream: {error}", entry.name));
        assert_eq!(
            contents.len(),
            entry.size,
            "{}: unpacked to another size",
            entry.name
        );

        contents
    }

    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.file(name).map(|contents| {
            std::str::from_utf8(contents)
                .unwrap_or_else(|error| panic!("{name}: not UTF-8: {error}"))
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name)
    }
}

#[derive(Debug, Default)]
pub struct BundleWriter {
    files: Vec<(String, Vec<u8>)>,
}

impl BundleWriter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_file(mut self, name: impl Into<String>, contents: impl Into<Vec<u8>>) -> Self {
        self.files.push((name.into(), contents.into()));

        self
    }

    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        let streams: Vec<Vec<u8>> = self
            .files
            .iter()
            .map(|(_, contents)| {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());

                encoder
                    .write_all(contents)
                    .expect("writing to memory succeeds");

                encoder.finish().expect("writing to memory succeeds")
            })
            .collect();
        let encode_size = |length: usize| {
            u32::try_from(length)
                .expect("a file under 4 GiB")
                .to_le_bytes()
        };
        let mut bytes = MAGIC.to_vec();

        bytes.push(VERSION);
        bytes.extend(encode_size(self.files.len()));
        for ((name, contents), stream) in self.files.iter().zip(&streams) {
            bytes.extend(
                u16::try_from(name.len())
                    .expect("a name under 64 KiB")
                    .to_le_bytes(),
            );
            bytes.extend(name.as_bytes());
            bytes.extend(encode_size(contents.len()));
            bytes.extend(encode_size(stream.len()));
        }

        for stream in streams {
            bytes.extend(stream);
        }

        bytes
    }
}
