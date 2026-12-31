use greybel_interpreter::{Heap, Value};

const VALUE_LENGTH: usize = 512;

pub(super) struct Entry {
    pub(super) name: String,
    pub(super) evaluate_name: Option<String>,
    pub(super) value: Value,
}

impl Entry {
    pub(super) fn from_map<'v>(
        heap: &Heap,
        entries: impl Iterator<Item = (&'v Value, &'v Value)>,
        parent: Option<&str>,
    ) -> Vec<Self> {
        entries
            .map(|(key, value)| {
                let (name, accessor) = match key {
                    Value::String(_) => {
                        let name = heap.display(key).to_string();
                        let accessor = Self::format_string_accessor(&name);

                        (name, Some(accessor))
                    }
                    Value::Number(_) => {
                        let name = Self::display(heap, key);
                        let accessor = format!("[{name}]");

                        (name, Some(accessor))
                    }
                    key => (Self::display(heap, key), None),
                };

                Self {
                    name,
                    evaluate_name: parent
                        .zip(accessor)
                        .map(|(parent, accessor)| format!("{parent}{accessor}")),
                    value: value.clone(),
                }
            })
            .collect()
    }

    pub(super) fn format_string_accessor(key: &str) -> String {
        format!("[\"{}\"]", key.replace('"', "\"\""))
    }

    pub(super) fn display(heap: &Heap, value: &Value) -> String {
        let text = match value {
            Value::String(text) => format!("\"{}\"", text.replace('"', "\"\"")),
            value => heap.display(value).to_string(),
        };

        match text.char_indices().nth(VALUE_LENGTH) {
            Some((end, _)) => format!("{}...", &text[..end]),
            None => text,
        }
    }
}
