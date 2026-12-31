use std::fmt::Write as _;

use sha2::{Digest, Sha256};

pub const WORLD_SECRET_LENGTH: usize = 32;

const BLOCK: usize = 64;
const PERMUTATION_KEY: &str = "permute-key-v1";
const ROUNDS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldSeed {
    secret: Vec<u8>,
}

impl WorldSeed {
    #[must_use]
    pub fn new(secret: Vec<u8>) -> Self {
        Self { secret }
    }

    #[must_use]
    pub fn secret(&self) -> &[u8] {
        &self.secret
    }

    #[must_use]
    pub fn derive_int(&self, label: &str, context: &[&str]) -> i32 {
        let number = self.derive_u32(label, context) & 0x7fff_ffff;

        i32::try_from(number).map_or(i32::MAX - 1, |number| {
            if number == i32::MAX {
                i32::MAX - 1
            } else {
                number
            }
        })
    }

    #[must_use]
    pub fn derive_u32(&self, label: &str, context: &[&str]) -> u32 {
        let hash = self.compute_hmac(label, context);

        u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]])
    }

    #[must_use]
    pub fn derive_u64(&self, label: &str, context: &[&str]) -> u64 {
        let hash = self.compute_hmac(label, context);

        u64::from_be_bytes([
            hash[0], hash[1], hash[2], hash[3], hash[4], hash[5], hash[6], hash[7],
        ])
    }

    #[must_use]
    pub fn permute_u32(&self, label: &str, value: u32) -> u32 {
        let keys = self.permutation_keys(label);
        let (mut left, mut right) = split_u32(value);

        for key in keys {
            (left, right) = (right, left ^ compute_feistel_round(right, key));
        }

        join_u16(left, right)
    }

    #[must_use]
    pub fn depermute_u32(&self, label: &str, permutation: u32) -> u32 {
        let keys = self.permutation_keys(label);
        let (mut left, mut right) = split_u32(permutation);

        for key in keys.into_iter().rev() {
            (left, right) = (right ^ compute_feistel_round(left, key), left);
        }

        join_u16(left, right)
    }

    fn permutation_keys(&self, label: &str) -> [u32; ROUNDS] {
        let hash = self.compute_hmac(PERMUTATION_KEY, &[label]);

        std::array::from_fn(|index| {
            let at = index * 4;

            u32::from_be_bytes([hash[at], hash[at + 1], hash[at + 2], hash[at + 3]])
        })
    }

    /// Each part is encoded as UTF-16 length, `:`, text, `|` to match `WorldSeed.BuildPayload`.
    fn compute_hmac(&self, label: &str, context: &[&str]) -> [u8; 32] {
        let mut payload = String::new();

        for part in std::iter::once(label).chain(context.iter().copied()) {
            let _ = write!(payload, "{}:{part}|", part.encode_utf16().count());
        }

        let mut key = [0_u8; BLOCK];

        if self.secret.len() > BLOCK {
            key[..32].copy_from_slice(&Sha256::digest(&self.secret));
        } else {
            key[..self.secret.len()].copy_from_slice(&self.secret);
        }

        let pad = |byte: u8| key.map(|key| key ^ byte);
        let inner = Sha256::new()
            .chain_update(pad(0x36))
            .chain_update(payload.as_bytes())
            .finalize();

        Sha256::new()
            .chain_update(pad(0x5c))
            .chain_update(inner)
            .finalize()
            .into()
    }
}

fn split_u32(value: u32) -> (u16, u16) {
    let [high_low, high_high, low_low, low_high] = value.to_be_bytes();

    (
        u16::from_be_bytes([high_low, high_high]),
        u16::from_be_bytes([low_low, low_high]),
    )
}

fn join_u16(left: u16, right: u16) -> u32 {
    (u32::from(left) << 16) | u32::from(right)
}

fn compute_feistel_round(value: u16, key: u32) -> u16 {
    let mix = u32::from(value) ^ key;
    let mix = (mix ^ (mix >> 16)).wrapping_mul(2_146_121_005);
    let mix = ((mix ^ (mix >> 15)).cast_signed()).wrapping_mul(-2_073_254_261);

    let [low, high, ..] = (mix ^ (mix.cast_unsigned() >> 16).cast_signed()).to_le_bytes();

    u16::from_le_bytes([low, high])
}
