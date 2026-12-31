use std::collections::BTreeSet;
use std::path::Path;

use greybel_mcp::ServerOptions;
use greybel_mcp::skills::SkillLibrary;
use serde_json::{Value, json};
use typedef_schema::{Name, Payload, Schema, TypeKind, VersionHistory};

use super::{Client, create_options};

pub const SKILL_WORD_ALLOWLIST: &[&str] = &[
    "clear_screen",
    "const",
    "create_window",
    "debugger",
    "device_ports",
    "exit",
    "general",
    "get_custom_object",
    "get_files",
    "get_folders",
    "get_lan_ip",
    "get_router",
    "get_shell",
    "gs",
    "import_code",
    "isa",
    "launch",
    "let",
    "ms",
    "null",
    "overflow",
    "poll_event",
    "poll_input",
    "port_info",
    "print",
    "shoot",
    "show",
    "src",
    "switch",
    "test",
    "typeof",
    "user_input",
    "util",
    "w",
    "wait",
    "wait_event",
    "whois",
];

pub async fn list_every_tool() -> Vec<Value> {
    let mut client = Client::connect(ServerOptions {
        allow_game: true,
        ..create_options()
    })
    .await;

    client.list_tools().await
}

pub fn iter_texts() -> impl Iterator<Item = &'static str> {
    SkillLibrary::SKILLS
        .iter()
        .flat_map(|skill| skill.files)
        .map(|file| file.text)
}

pub fn extract_backticked_words(text: &str) -> BTreeSet<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .next()
                    .is_some_and(|char| char.is_ascii_lowercase())
                && word
                    .chars()
                    .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '_')
        })
        .map(str::to_owned)
        .collect()
}

pub fn collect_schema_model_words(words: &mut BTreeSet<String>) {
    for name in ["greybel", "doctor"] {
        collect_model_words(name, words);
    }
}

fn collect_model_words(name: &str, words: &mut BTreeSet<String>) {
    let folder = Path::new(env!("SCHEMAS")).join(name);
    let history = VersionHistory::<Schema>::load(&folder)
        .unwrap_or_else(|error| panic!("schemas/{name} loads: {error}"));
    let schema = &history.latest().expect("a version").definition;
    let collect_field_keys = |fields: &[typedef_schema::Field]| {
        fields
            .iter()
            .map(|field| Name::from_snake(&field.name).to_camel())
            .collect::<Vec<_>>()
    };

    for declaration in schema.types() {
        match &declaration.kind {
            TypeKind::Struct { fields, .. } => words.extend(collect_field_keys(fields.as_slice())),
            TypeKind::Enumeration(members) => words.extend(
                members
                    .iter()
                    .map(|member| declaration.to_item_text(&member.name)),
            ),
            TypeKind::Union(variants) => {
                for variant in variants {
                    words.insert(declaration.to_item_text(&variant.name));
                    if let Payload::Fields(fields) = &variant.payload {
                        words.extend(collect_field_keys(fields.as_slice()));
                    }
                }
            }
        }
    }
}

pub fn collect_schema_words(schema: &Value, words: &mut BTreeSet<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Object(properties)) = fields.get("properties") {
                words.extend(properties.keys().cloned());
            }

            for key in ["const", "enum"] {
                match fields.get(key) {
                    Some(Value::String(value)) => {
                        words.insert(value.clone());
                    }
                    Some(Value::Array(values)) => {
                        words.extend(values.iter().filter_map(Value::as_str).map(str::to_owned));
                    }
                    _ => {}
                }
            }

            for value in fields.values() {
                collect_schema_words(value, words);
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_schema_words(value, words);
            }
        }
        _ => {}
    }
}

pub fn extract_json_examples() -> Vec<Value> {
    iter_texts()
        .flat_map(|text| text.split("```json\n").skip(1))
        .map(|block| {
            let json = block.split("```").next().unwrap_or_default();

            serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}: {json}"))
        })
        .collect()
}

pub fn extract_game_queries() -> Vec<String> {
    let (_, file) =
        SkillLibrary::find_file("skill://greyhack-assistant/references/game-queries.md")
            .expect("the game queries");

    file.text
        .split("```greyscript\n")
        .skip(1)
        .map(|block| block.split("```").next().unwrap_or_default().to_owned())
        .collect()
}

pub async fn fetch_guide_chapter_ids() -> Vec<String> {
    let mut client = Client::connect(create_options()).await;
    let (text, _) = client.call("guide_read", json!({})).await;

    text.lines()
        .filter_map(|line| line.split_once(" (").map(|(id, _)| id.to_owned()))
        .collect()
}
