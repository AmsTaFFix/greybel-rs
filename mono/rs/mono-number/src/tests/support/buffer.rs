use super::super::{DecimalDigitContainer, NumberBuffer, PRINTED_DECIMALS};

pub(super) fn create_reference_buffer(value: f64, precision: i32) -> NumberBuffer {
    let mut number = NumberBuffer::new();

    number.precision = precision;
    number.sign = value.is_sign_negative();

    let precision = precision as usize;
    let printed_digits = DecimalDigitContainer::new(value, PRINTED_DECIMALS);

    number.scale = printed_digits.exponent + 1;
    number.digits[..precision].copy_from_slice(&printed_digits.digits[..precision]);
    if printed_digits.digits[precision] >= b'5' {
        let mut index = precision - 1;

        while number.digits[index] == b'9' && index > 0 {
            number.digits[index] = b'0';
            index -= 1;
        }

        if index == 0 && number.digits[index] == b'9' {
            number.digits[index] = b'1';
            number.scale += 1;
        } else {
            number.digits[index] += 1;
        }
    }

    number
}

pub(super) fn generate_values() -> impl Iterator<Item = f64> {
    let mut state = 0x5eed_u64;
    let mut next_value = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);

        let mut mixed_value = state;

        mixed_value = (mixed_value ^ (mixed_value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed_value = (mixed_value ^ (mixed_value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        mixed_value ^ (mixed_value >> 31)
    };
    let ties = (0..2000_u64).flat_map(|index| {
        let integer = 1_000_000_000_000_000_u64 + index * 10 + 5;

        [
            integer as f64,
            (index as f64 + 0.5) / 1e6,
            (index * 2 + 1) as f64 / 1024.0,
        ]
    });
    let random_values = (0..200_000).map(move |_| f64::from_bits(next_value()));

    ties.chain(random_values)
        .filter(|value| value.is_finite() && *value != 0.0)
}
