use rand_core::{Rng as _, SeedableRng};
use rand_xoshiro::SplitMix64;

pub const HEX_DIGITS: &[u8] = b"0123456789ABCDEF";
pub const LOWERCASE_ALPHANUMERIC: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
pub const ALPHANUMERIC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
/// Distinguishes `["ab", "c"]` from `["a", "bc"]`.
const PART_SEPARATOR: u8 = 0xff;

fn extend_fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }

    hash
}

#[must_use]
pub fn hash_fnv1a_64(text: &str) -> u64 {
    extend_fnv1a(FNV_OFFSET, text.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng(SplitMix64);

impl Rng {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(SplitMix64::seed_from_u64(seed))
    }

    /// Independent of draw order elsewhere.
    #[must_use]
    pub fn from_parts(seed: u64, parts: &[&str]) -> Self {
        let hash = parts.iter().fold(seed ^ FNV_OFFSET, |hash, part| {
            extend_fnv1a(extend_fnv1a(hash, part.as_bytes()), &[PART_SEPARATOR])
        });

        Self::new(hash)
    }

    /// All routers and switches in the network share this root password.
    #[must_use]
    pub fn derive_root_password_rng(seed: u64, public_ip: &str) -> Self {
        Self::from_parts(seed, &[public_ip, crate::ROOT_USER])
    }

    #[must_use]
    pub fn state(&self) -> u64 {
        u64::from_le_bytes(self.0.state())
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }

    pub fn skip(&mut self, draws: usize) {
        for _ in 0..draws {
            self.next_u64();
        }
    }

    #[must_use]
    pub fn fork(&mut self, label: &str) -> Self {
        Self::new(self.next_u64() ^ hash_fnv1a_64(label))
    }

    pub fn draw_in_range(&mut self, min: u32, max: u32) -> u32 {
        let span = u64::from(max - min) + 1;

        min + u32::try_from(self.next_u64() % span).expect("below the span")
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.draw_index(items.len())]
    }

    pub fn take<T>(&mut self, items: &mut Vec<T>) -> T {
        let at = self.draw_index(items.len());

        items.remove(at)
    }

    pub fn draw_index(&mut self, len: usize) -> usize {
        let last = u32::try_from(len - 1).expect("a short list");

        self.draw_in_range(0, last) as usize
    }

    pub fn draw_text(&mut self, alphabet: &[u8], len: u32) -> String {
        (0..len).map(|_| char::from(*self.pick(alphabet))).collect()
    }

    pub fn draw_hex(&mut self, len: u32) -> String {
        self.draw_text(HEX_DIGITS, len)
    }

    pub fn draw_mac(&mut self) -> String {
        (0..6)
            .map(|_| self.draw_hex(2))
            .collect::<Vec<_>>()
            .join(":")
    }

    /// `NpcInfo.NpcInfo` draws the nine digits in one number.
    pub fn draw_phone(&mut self) -> String {
        format!(
            "{}{}",
            self.draw_in_range(1, 9),
            self.draw_in_range(10_000_000, 99_999_999)
        )
    }

    pub fn draw_public_ip(&mut self) -> String {
        loop {
            let address = format!(
                "{}.{}.{}.{}",
                self.draw_in_range(1, 255),
                self.draw_in_range(0, 255),
                self.draw_in_range(0, 255),
                self.draw_in_range(1, 254)
            );

            if !crate::is_group_reserved_ip(&address) {
                return address;
            }
        }
    }
}
