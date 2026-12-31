#![allow(dead_code)]

use greybel_io::{Key, Side};
use greybel_test_support::binary::parse_hex;
use serde_json::Value;

/// Shared with the TypeScript package's tests.
pub const MESSAGES: &str = include_str!("../../../greybel-io-web/tests/fixtures/messages.json");

pub fn read_fixture(path: &[&str]) -> Vec<u8> {
    let messages: Value = serde_json::from_str(MESSAGES).expect("valid json");
    let value = path.iter().fold(messages, |value, key| value[key].clone());

    parse_hex(value.as_str().expect("a fixture in hex"))
}

pub fn keys() -> [(&'static str, Key); 5] {
    [
        ("char", Key::Char('a')),
        ("up", Key::Up),
        ("pageDown", Key::PageDown),
        ("f5", Key::F(5)),
        ("leftShift", Key::Shift(Side::Left)),
    ]
}
