use std::io::{Read as _, Write as _};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use typecast_core::{Codec, Decode, Encode};
use typecast_json::{Json, JsonReader};
use typedef_core::Bytes;

pub trait Payload: Sized {
    fn compress(data: &[u8]) -> Self;

    #[must_use]
    fn from_text(text: &str) -> Self {
        Self::compress(text.as_bytes())
    }

    #[must_use]
    fn from_json<T: Encode<Json> + ?Sized>(value: &T) -> Self {
        Self::compress(&Json::to_bytes(value).unwrap_or_default())
    }

    fn decompress(&self) -> std::io::Result<Vec<u8>>;

    #[must_use]
    fn decode_text(&self) -> String {
        self.decompress()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    }

    #[must_use]
    fn decode_json<T: Decode<Json>>(&self) -> Option<T> {
        let data = self.decompress().ok()?;
        let mut reader = JsonReader::new(&data);
        let value = T::decode(&mut reader).ok()?;

        reader.verify_end().ok().map(|()| value)
    }
}

impl Payload for Bytes {
    fn compress(data: &[u8]) -> Self {
        if data.len() < 24 {
            return Self(encode_raw(data));
        }

        let mut archive = Vec::with_capacity(data.len() + 1);

        archive.push(1);
        {
            let mut encoder = GzEncoder::new(&mut archive, Compression::default());

            encoder.write_all(data).expect("a Vec writes");
            encoder.finish().expect("a Vec writes");
        }

        if compute_base64_len(archive.len()) >= compute_base64_len(data.len() + 1) {
            Self(encode_raw(data))
        } else {
            Self(archive)
        }
    }

    fn decompress(&self) -> std::io::Result<Vec<u8>> {
        decompress(&self.0)
    }
}

fn encode_raw(data: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(data.len() + 1);

    raw.push(0);
    raw.extend_from_slice(data);

    raw
}

fn compute_base64_len(bytes: usize) -> usize {
    bytes.div_ceil(3) * 4
}

fn decompress(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let Some((mode, payload)) = bytes.split_first() else {
        return Ok(Vec::new());
    };

    if *mode == 0 {
        return Ok(payload.to_vec());
    }

    let mut data = Vec::new();

    GzDecoder::new(payload).read_to_end(&mut data)?;

    Ok(data)
}
