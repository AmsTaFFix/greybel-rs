use std::path::Path;

use serde_json::{Map, Value as Json, json};
use typedef_schema::{
    Field, Literal, Member, Name, NumberKind, Schema, SchemaLibrary, TypeDeclaration, TypeKind,
    TypeShape, Value,
};

const SETTING_TAG: &str = "vscode_setting";
const SECTION_TAG: &str = "vscode_section";
const FORMAT_TAG: &str = "vscode_format";

pub struct VsCodeSettingTable {
    schema: Schema,
    root: &'static str,
}

impl VsCodeSettingTable {
    pub fn load_all() -> [Self; 3] {
        [
            Self::load("greybel", "Manifest"),
            Self::load("language-server", "LanguageServerSettings"),
            Self::load("greybel-vs", "ExtensionSettings"),
        ]
    }

    pub fn load(name: &str, root: &'static str) -> Self {
        let schemas = Path::new(env!("SCHEMAS"));
        let history = SchemaLibrary::new([schemas.to_owned()])
            .load::<Schema>(&schemas.join(name))
            .unwrap_or_else(|error| panic!("schemas/{name} loads: {error}"));
        let version = history.latest().expect("the schema has a version");

        Self {
            schema: version.definition.clone(),
            root,
        }
    }

    pub fn find_default(&self, path: &[&str]) -> Value {
        let mut declaration = self.find_root();
        let mut default = Value::Null;

        for key in path {
            let field = self
                .schema
                .resolve_struct_fields(declaration)
                .into_iter()
                .find(|field| field.to_json_key() == *key)
                .unwrap_or_else(|| panic!("no field `{key}`"));

            default = self.schema.resolve_default(field).unwrap_or(Value::Null);

            if let Some(inner) = self.schema.resolve_struct(&field.ty) {
                declaration = inner;
            }
        }

        default
    }

    fn find_root(&self) -> &TypeDeclaration {
        self.schema
            .find_declaration(self.root)
            .unwrap_or_else(|| panic!("the schema declares {}", self.root))
    }

    pub fn to_json(&self) -> Json {
        let manifest = self.find_root();
        let mut settings = Vec::new();

        self.collect(manifest, None, &Value::StructDefaults, &mut settings);

        Json::Array(settings)
    }

    fn collect(
        &self,
        declaration: &TypeDeclaration,
        section: Option<&str>,
        default: &Value,
        settings: &mut Vec<Json>,
    ) {
        for field in self.schema.resolve_struct_fields(declaration) {
            let value = match default {
                Value::Null => Value::Null,
                _ if field.flatten => Value::StructDefaults,
                _ => self.schema.resolve_default(field).unwrap_or(Value::Null),
            };

            if let Some(setting) = Self::find_text(field, SETTING_TAG) {
                let key = section
                    .map_or_else(|| setting.clone(), |section| format!("{section}.{setting}"));

                settings.push(self.describe(field, key, &value));
            } else if let Some(inner) = self.schema.resolve_struct(&field.ty) {
                let inner_section = Self::find_text(field, SECTION_TAG);

                self.collect(
                    inner,
                    inner_section.as_deref().or(section),
                    &value,
                    settings,
                );
            }
        }
    }

    fn describe(&self, field: &Field, key: String, default: &Value) -> Json {
        let format = Self::find_member(field, FORMAT_TAG)
            .map(|member| Name::from_pascal(&member).to_camel());
        let shape = self.schema.resolve_shape(&field.ty);
        let mut setting = Map::new();

        setting.insert("key".to_owned(), json!(key));
        setting.insert(
            "default".to_owned(),
            self.format_default(default, &shape, format.as_deref()),
        );

        if format.is_some() {
            return Json::Object(setting);
        }

        match shape.non_null() {
            TypeShape::Enumeration(name) => self.add_members(&mut setting, name),
            TypeShape::Number(kind, range) => Self::add_bounds(&mut setting, *kind, range),
            TypeShape::Record { key, value, .. } => {
                if let TypeShape::Enumeration(name) = &**key {
                    setting.insert(
                        "propertyNames".to_owned(),
                        json!({ "enum": self.list_texts(name) }),
                    );
                }

                setting.insert(
                    "additionalProperties".to_owned(),
                    self.describe_value(value),
                );
            }
            TypeShape::List(item, _) => {
                setting.insert("items".to_owned(), self.describe_value(item.non_null()));
            }
            _ => {}
        }

        Json::Object(setting)
    }

    fn add_members(&self, setting: &mut Map<String, Json>, name: &str) {
        let declaration = self.find_enumeration(name);
        let TypeKind::Enumeration(members) = &declaration.kind else {
            unreachable!("`find_enumeration` returns enumerations");
        };

        setting.insert("enum".to_owned(), json!(self.list_texts(name)));

        if members.iter().all(|member| !member.docs.lines().is_empty()) {
            let descriptions: Vec<String> = members
                .iter()
                .map(|member| member.docs.lines().join(" "))
                .collect();

            setting.insert("markdownEnumDescriptions".to_owned(), json!(descriptions));
        }
    }

    fn add_bounds(
        setting: &mut Map<String, Json>,
        kind: NumberKind,
        range: &typedef_schema::Range,
    ) {
        let parse = |digits: &Option<String>| {
            digits
                .as_deref()
                .map(|digits| digits.parse::<i64>().expect("an integer bound"))
        };
        let is_unsigned = matches!(
            kind,
            NumberKind::U8
                | NumberKind::U16
                | NumberKind::U32
                | NumberKind::U64
                | NumberKind::Fixed32
                | NumberKind::Fixed64
        );

        if let Some(minimum) = parse(&range.min).or(is_unsigned.then_some(0)) {
            setting.insert("minimum".to_owned(), json!(minimum));
        }

        let type_maximum = match kind {
            NumberKind::U8 => Some(i64::from(u8::MAX)),
            NumberKind::U16 => Some(i64::from(u16::MAX)),
            _ => None,
        };

        if let Some(maximum) = parse(&range.max).or(type_maximum) {
            setting.insert("maximum".to_owned(), json!(maximum));
        }
    }

    fn describe_value(&self, value: &TypeShape<'_>) -> Json {
        match value {
            TypeShape::Enumeration(name) => {
                json!({ "type": "string", "enum": self.list_texts(name) })
            }
            TypeShape::Bool => json!({ "type": "boolean" }),
            TypeShape::Number(..) => json!({ "type": "number" }),
            _ => json!({ "type": "string" }),
        }
    }

    fn format_default(&self, default: &Value, shape: &TypeShape<'_>, format: Option<&str>) -> Json {
        let value = self.to_json_value(default, shape);

        match (format, &value) {
            (Some("commaList"), Json::Array(items)) => json!(Self::join(items, ",")),
            (Some("spaceList"), Json::Array(items)) => json!(Self::join(items, " ")),
            (Some("first"), Json::Array(items)) => items.first().cloned().unwrap_or(Json::Null),
            _ => value,
        }
    }

    fn join(items: &[Json], separator: &str) -> String {
        items
            .iter()
            .filter_map(Json::as_str)
            .collect::<Vec<_>>()
            .join(separator)
    }

    fn to_json_value(&self, value: &Value, shape: &TypeShape<'_>) -> Json {
        match (value, shape.non_null()) {
            (Value::Bool(value), _) => json!(value),
            (Value::Integer(value), _) => {
                json!(i64::try_from(*value).expect("a default within i64"))
            }
            (Value::Float(value), _) => json!(value),
            (Value::Text(text), _) => json!(text),
            (Value::Char(char), _) => json!(char.to_string()),
            (Value::Member { name, .. }, TypeShape::Enumeration(enumeration)) => {
                json!(self.find_enumeration(enumeration).to_item_text(name))
            }
            (Value::List(items), TypeShape::List(item, _)) => Json::Array(
                items
                    .iter()
                    .map(|value| self.to_json_value(value, item))
                    .collect(),
            ),
            (Value::Record(entries), TypeShape::Record { key, value, .. }) => Json::Object(
                entries
                    .iter()
                    .map(|(entry_key, entry_value)| {
                        let Json::String(entry_key) = self.to_json_value(entry_key, key) else {
                            unreachable!("record keys are strings or enumeration members");
                        };

                        (entry_key, self.to_json_value(entry_value, value))
                    })
                    .collect(),
            ),
            _ => Json::Null,
        }
    }

    fn list_texts(&self, name: &str) -> Vec<String> {
        let declaration = self.find_enumeration(name);
        let TypeKind::Enumeration(members) = &declaration.kind else {
            unreachable!("`find_enumeration` returns enumerations");
        };

        members
            .iter()
            .map(|member: &Member| declaration.to_item_text(&member.name))
            .collect()
    }

    fn find_enumeration(&self, name: &str) -> &TypeDeclaration {
        self.schema
            .find_declaration(name)
            .filter(|declaration| matches!(declaration.kind, TypeKind::Enumeration(_)))
            .unwrap_or_else(|| panic!("`{name}` is an enumeration"))
    }

    fn find_text(field: &Field, tag: &str) -> Option<String> {
        match field.tags.find_all(tag).next()?.value.as_ref()? {
            Literal::Text(text) => Some(text.clone()),
            _ => None,
        }
    }

    fn find_member(field: &Field, tag: &str) -> Option<String> {
        match field.tags.find_all(tag).next()?.value.as_ref()? {
            Literal::Name(member) => Some(member.clone()),
            _ => None,
        }
    }
}
