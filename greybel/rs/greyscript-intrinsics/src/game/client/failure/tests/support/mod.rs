use greyhack_behaviour::Refusal;

use crate::game::client::failure::format_refusal;

pub fn format_test_refusal(refusal: &Refusal) -> String {
    format_refusal("test", refusal).expect("text refusal")
}
