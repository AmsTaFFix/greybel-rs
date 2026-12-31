#[must_use]
pub fn hash_timestamp(text: &str) -> u32 {
    text.encode_utf16().fold(2_166_136_261_u32, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(16_777_619)
    })
}

const TEMPLATE_AGE_RANGE_MINUTES: u32 = 43_200;

#[must_use]
pub fn derive_template_timestamp(parent_timestamp: u64, name: &str) -> u64 {
    let age_minutes = 1 + u64::from(hash_timestamp(name) % TEMPLATE_AGE_RANGE_MINUTES);

    parent_timestamp.saturating_sub(age_minutes * 60)
}
