use std::path::Path;

use serde_json::Value;
use typecast_core::{Codec, Decode};
use typecast_json::Json;
use typecast_termbase::TermbaseWriter;

pub struct CommandFixture {
    value: Value,
    is_stale: bool,
}

impl CommandFixture {
    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/commands.json");

    pub fn read() -> Self {
        Self {
            value: serde_json::from_str(&std::fs::read_to_string(Self::PATH).expect("the fixture"))
                .expect("valid JSON"),
            is_stale: false,
        }
    }

    pub fn decode_json<T: Decode<Json>>(value: &Value) -> T {
        Json::from_bytes(value.to_string().as_bytes()).expect("a value of the schema")
    }

    pub fn replace_numbers(value: &mut Value, number: u64) {
        match value {
            Value::Number(_) => *value = Value::from(number),
            Value::Array(items) => {
                for item in items {
                    Self::replace_numbers(item, number);
                }
            }
            Value::Object(entries) => {
                for entry in entries.values_mut() {
                    Self::replace_numbers(entry, number);
                }
            }
            _ => {}
        }
    }

    pub fn batches(&self) -> &[Value] {
        self.value["batches"].as_array().expect("batches")
    }

    pub fn responses(&self) -> &[Value] {
        self.value["responses"].as_array().expect("responses")
    }

    pub fn invalid_lines(&self) -> &[Value] {
        self.value["invalid_lines"]
            .as_array()
            .expect("invalid lines")
    }

    pub fn non_command_lines(&self) -> Vec<&str> {
        self.value["not_lines"]
            .as_array()
            .expect("other lines")
            .iter()
            .map(|line| line.as_str().expect("a line"))
            .collect()
    }

    pub fn sequences(&self) -> &[Value] {
        self.value["sequences"].as_array().expect("sequences")
    }

    pub fn keys(&self) -> &[Value] {
        self.value["keys"].as_array().expect("keys")
    }

    pub fn unknown_keys(&self) -> Vec<&str> {
        self.value["unknown_keys"]
            .as_array()
            .expect("unknown keys")
            .iter()
            .map(|text| text.as_str().expect("a text"))
            .collect()
    }

    pub fn valid_lines(&self) -> &[Value] {
        self.value["valid_lines"].as_array().expect("valid lines")
    }

    pub fn create_line(case: &Value) -> String {
        let mut writer = TermbaseWriter::new();

        if let Some(bytes) = case["packed"].as_array() {
            let bytes: Vec<u8> = bytes
                .iter()
                .map(|byte| u8::try_from(byte.as_u64().expect("a byte")).expect("a byte"))
                .collect();

            writer.write_packed_bytes(&bytes);
        }

        format!(
            "\u{1b}]gb;{}{}\u{7}",
            case["body"].as_str().expect("a body"),
            writer.buffer()
        )
    }

    pub fn set_values(&mut self, section: &str, field: &str, values: Vec<Value>) {
        for (case, value) in self.value[section]
            .as_array_mut()
            .expect("a section")
            .iter_mut()
            .zip(values)
        {
            if case[field] != value {
                case[field] = value;
                self.is_stale = true;
            }
        }
    }

    pub fn verify(self) {
        if !self.is_stale {
            return;
        }

        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&self.value).expect("JSON");

            std::fs::write(Path::new(Self::PATH), text + "\n").expect("the fixture");

            return;
        }

        panic!("tests/fixtures/commands.json has stale lines; run with UPDATE_FIXTURES=1");
    }
}
