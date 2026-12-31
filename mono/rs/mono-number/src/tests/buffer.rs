#[path = "support/buffer.rs"]
mod support;

use support::{create_reference_buffer, generate_values};

use super::*;

#[test]
fn should_guard_digits_that_match_all_printed_digits() {
    let cases =
        generate_values().flat_map(|value| [7, 9, 15, 17].map(|precision| (value, precision)));
    let outcomes = cases.map(|(value, precision)| {
        let fast_buffer = NumberBuffer::from_f64(value, precision);
        let exact_buffer = create_reference_buffer(value, precision);

        (value, precision, fast_buffer, exact_buffer)
    });

    for (value, precision, fast_buffer, exact_buffer) in outcomes {
        assert_eq!(
            (fast_buffer.scale, &fast_buffer.digits[..precision as usize]),
            (
                exact_buffer.scale,
                &exact_buffer.digits[..precision as usize]
            ),
            "{value:e} with {precision} digits"
        );
    }
}
