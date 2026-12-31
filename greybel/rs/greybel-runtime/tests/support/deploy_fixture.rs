use serde_json::Value;

pub struct DeployFixture(Value);

pub const CODEC: &str = include_str!("../../../greybel-deploy/script/codec.src");
pub const CODEC_URI: &str = "file:///project/codec.src";

impl DeployFixture {
    pub const DUMP: &str = "dump = function(value)
\tif value isa map then
\t\tkeys = value.indexes
\t\tkeys.sort
\t\tentries = []
\t\tfor key in keys
\t\t\tentries.push(key + \":\" + dump(value[key]))
\t\tend for
\t\treturn \"{\" + entries.join(\",\") + \"}\"
\tend if
\tif value isa list then
\t\titems = []
\t\tfor item in value
\t\t\titems.push(dump(item))
\t\tend for
\t\treturn \"[\" + items.join(\",\") + \"]\"
\tend if
\tif value isa string then return char(34) + value + char(34)
\treturn str(value)
end function
";

    pub fn read() -> Self {
        let text = include_str!("../../../greybel-deploy/tests/fixtures/deploy.json");

        Self(serde_json::from_str(text).expect("valid JSON"))
    }

    pub fn cases(&self, section: &str) -> &[Value] {
        self.0[section].as_array().expect("a section")
    }

    pub fn dump(value: &Value) -> String {
        match value {
            Value::Object(fields) => {
                if let [(variant, inner)] = fields.iter().collect::<Vec<_>>()[..]
                    && variant.starts_with(char::is_uppercase)
                {
                    let mut inner = inner.as_object().cloned().unwrap_or_default();

                    inner.insert("kind".to_owned(), Value::from(Self::to_snake(variant)));

                    return Self::dump(&Value::Object(inner));
                }

                let mut entries: Vec<(String, String)> = fields
                    .iter()
                    .map(|(key, value)| (Self::to_snake(key), Self::dump(value)))
                    .collect();

                entries.sort();

                let entries: Vec<String> = entries
                    .into_iter()
                    .map(|(key, value)| format!("{key}:{value}"))
                    .collect();

                format!("{{{}}}", entries.join(","))
            }
            Value::Array(items) => format!(
                "[{}]",
                items.iter().map(Self::dump).collect::<Vec<_>>().join(",")
            ),
            Value::String(text) => format!("\"{text}\""),
            Value::Bool(flag) => u8::from(*flag).to_string(),
            other => other.to_string(),
        }
    }

    pub fn to_greyscript(text: &str) -> String {
        let mut parts = Vec::new();
        let mut literal = String::new();

        for character in text.chars() {
            if character.is_control() {
                parts.push(format!("\"{literal}\""));
                parts.push(format!("char({})", u32::from(character)));
                literal.clear();
            } else if character == '"' {
                literal.push_str("\"\"");
            } else {
                literal.push(character);
            }
        }

        parts.push(format!("\"{literal}\""));

        parts.join(" + ")
    }

    fn to_snake(name: &str) -> String {
        let mut snake = String::new();

        for (index, character) in name.chars().enumerate() {
            if character.is_uppercase() {
                if index > 0 {
                    snake.push('_');
                }

                snake.extend(character.to_lowercase());
            } else {
                snake.push(character);
            }
        }

        snake
    }
}
