use super::batch::BatchError;
use crate::{Command, Point};

/// `greybel pack` 1.0.0 to 1.0.3 wrote image batches in typeport's encoding revision 0, which typeport 1.0 can't
/// decode. Players still have these upload files in the game.
pub(super) struct ImageBatchReader<'a> {
    bytes: &'a [u8],
}

impl<'a> ImageBatchReader<'a> {
    const CONTINUATION: u8 = 0x80;
    const IMAGE: u32 = 15;
    const PIVOT_FLAG: u8 = 1;

    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub(super) const fn unread_len(&self) -> usize {
        self.bytes.len()
    }

    pub(super) fn read_length(&mut self) -> Result<usize, BatchError> {
        Ok(self.read_varint()? as usize)
    }

    pub(super) fn read_image(&mut self) -> Result<Command, BatchError> {
        let variant = self.read_varint()?;

        if variant != Self::IMAGE {
            return Err(Self::create_error(format!(
                "command variant {variant} isn't an image"
            )));
        }

        let [flags] = self.read_chunk()?;
        let image = self.read_varint()?;
        let width = self.read_varint()?;
        let height = self.read_varint()?;
        let pivot = Point {
            x: f64::from_le_bytes(self.read_chunk()?),
            y: f64::from_le_bytes(self.read_chunk()?),
        };
        let pixel_count = self.read_length()?;
        let mut pixels = Vec::with_capacity(pixel_count.min(self.unread_len()));

        for _ in 0..pixel_count {
            pixels.push(
                u16::try_from(self.read_varint()?)
                    .map_err(|_| Self::create_error("a pixel is too large"))?,
            );
        }

        Ok(Command::Image {
            image,
            width,
            height,
            has_pivot: flags & Self::PIVOT_FLAG != 0,
            pivot,
            pixels,
        })
    }

    pub(super) fn verify_end(&self) -> Result<(), BatchError> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(Self::create_error("trailing input"))
        }
    }

    /// Little-endian groups of 7 bits, each byte but the last with its high bit set.
    fn read_varint(&mut self) -> Result<u32, BatchError> {
        let mut value = 0_u64;

        for shift in (0..35).step_by(7) {
            let [byte] = self.read_chunk()?;

            value |= u64::from(byte & !Self::CONTINUATION) << shift;

            if byte & Self::CONTINUATION == 0 {
                return u32::try_from(value)
                    .map_err(|_| Self::create_error("a number is too large"));
            }
        }

        Err(Self::create_error("a number is too large"))
    }

    fn read_chunk<const N: usize>(&mut self) -> Result<[u8; N], BatchError> {
        let (chunk, bytes) = self
            .bytes
            .split_first_chunk()
            .ok_or_else(|| Self::create_error("unexpected end of input"))?;

        self.bytes = bytes;

        Ok(*chunk)
    }

    fn create_error(message: impl Into<String>) -> BatchError {
        BatchError::Binary(message.into())
    }
}
