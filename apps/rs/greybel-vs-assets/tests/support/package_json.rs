use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

use super::vscode_settings::VsCodeSettingTable;

const SCHEMA_PARTS: [&str; 7] = [
    "enum",
    "markdownEnumDescriptions",
    "minimum",
    "maximum",
    "propertyNames",
    "additionalProperties",
    "items",
];

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
enum Node {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Node>),
    Object(IndexMap<String, Node>),
}

impl Node {
    fn from_value(value: &Value) -> Self {
        serde_json::from_value(value.clone()).expect("JSON converts")
    }

    fn as_object_mut(&mut self) -> &mut IndexMap<String, Node> {
        match self {
            Self::Object(object) => object,
            _ => panic!("a JSON object"),
        }
    }
}

pub struct PackageJson {
    root: Node,
}

impl PackageJson {
    pub fn parse(text: &str) -> Self {
        Self {
            root: serde_json::from_str(text).expect("package.json is JSON"),
        }
    }

    pub fn apply(&mut self, table: &VsCodeSettingTable) {
        let Value::Array(settings) = table.to_json() else {
            unreachable!("`to_json` lists the settings");
        };

        for setting in &settings {
            let key = setting["key"].as_str().expect("a setting key");
            let declaration = self.find_setting(key).unwrap_or_else(|| {
                panic!("package.json declares no setting {key}, which greybel.json mirrors")
            });

            declaration.shift_remove("enumDescriptions");
            for part in SCHEMA_PARTS {
                match setting.get(part) {
                    Some(value) => {
                        declaration.insert(part.to_owned(), Node::from_value(value));
                    }
                    None => {
                        declaration.shift_remove(part);
                    }
                }
            }

            let default = Node::from_value(&setting["default"]);
            let is_nullable = match declaration.get("type") {
                Some(Node::String(ty)) => ty == "null",
                Some(Node::Array(types)) => types.contains(&Node::String("null".to_owned())),
                _ => false,
            };

            if default == Node::Null && !is_nullable {
                declaration.shift_remove("default");
            } else {
                declaration.insert("default".to_owned(), default);
            }
        }
    }

    pub fn to_text(&self) -> String {
        format!(
            "{}\n",
            serde_json::to_string_pretty(&self.root).expect("JSON serializes")
        )
    }

    fn find_setting(&mut self, key: &str) -> Option<&mut IndexMap<String, Node>> {
        let Some(Node::Object(contributes)) = self.root.as_object_mut().get_mut("contributes")
        else {
            return None;
        };
        let Some(Node::Array(groups)) = contributes.get_mut("configuration") else {
            return None;
        };

        groups
            .iter_mut()
            .find_map(|group| match group.as_object_mut().get_mut("properties") {
                Some(Node::Object(properties)) => properties.get_mut(key).map(Node::as_object_mut),
                _ => None,
            })
    }
}
