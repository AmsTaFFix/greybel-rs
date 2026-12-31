#![allow(dead_code)]

pub mod cases;

use std::fmt::{Debug, Display};

use meta_utils::{Container, LocalizedDefinition, Variation};

pub fn format_signature(definitions: &str) -> String {
    format!(r#"{{"type": "thing", "extends": "map", "definitions": {{{definitions}}}}}"#)
}

pub fn assert_rejected<T: Debug, E: Display>(result: Result<T, E>, message: &str) {
    let error = result.expect_err("the payload is invalid");

    assert!(
        error.to_string().contains(message),
        "expected an error containing {message:?}, got: {error}"
    );
}

pub fn create_hidden_type_container() -> Container {
    let mut container = Container::new();

    container
        .add_signature_json(&format_signature(r#""size": {"type": "number"}"#))
        .expect("valid payload");
    container
        .add_signature_json(r#"{"type": "thing", "hidden": true, "definitions": {}}"#)
        .expect("valid payload");

    container
}

pub fn format_function(name: &str) -> String {
    format!(r#""{name}": {{"id": "{name}", "type": "function", "returns": ["number"]}}"#)
}

pub fn add(container: &mut Container, type_name: &str, extends: Option<&str>, names: &[&str]) {
    let definitions: Vec<String> = names.iter().map(|name| format_function(name)).collect();
    let extends = extends.map_or(String::new(), |parent| format!(r#""extends": "{parent}","#));

    container
        .add_signature_json(&format!(
            r#"{{"type": "{type_name}", {extends} "definitions": {{{}}}}}"#,
            definitions.join(",")
        ))
        .expect("valid payload");
}

pub fn origin(found: Option<LocalizedDefinition<'_>>) -> Option<&str> {
    found.map(|found| found.origin())
}

pub fn create_inheritance_container() -> Container {
    let mut container = Container::new();

    add(&mut container, "map", None, &["len", "keys"]);
    add(&mut container, "thing", Some("map"), &["size", "len"]);
    add(&mut container, "secret", Some("map"), &["hidden_only"]);
    container
        .add_signature_json(r#"{"type": "secret", "hidden": true, "definitions": {}}"#)
        .expect("valid payload");
    add(&mut container, "child", Some("secret"), &["own"]);
    container
        .add_descriptions_json("en", "map", r#"{"keys": {"description": "The keys."}}"#)
        .expect("valid payload");

    container
}

pub fn create_container_without_size() -> Container {
    let mut container = Container::new();

    add(&mut container, "thing", Some("map"), &[]);

    container
}

pub fn create_container_with_size() -> Container {
    let mut container = create_container_without_size();

    add(&mut container, "thing", None, &["size"]);

    container
}

pub fn create_search_excluded_container() -> Container {
    let mut container = create_container_with_size();

    container.exclude_from_search("thing");

    container
}

pub fn create_search_included_container() -> Container {
    let mut container = create_search_excluded_container();

    container.include_in_search("thing");

    container
}

pub fn create_described_container() -> Container {
    let mut container = create_search_included_container();

    container
        .add_descriptions_json("en", "other", r#"{"$meta": {"description": "Other."}}"#)
        .expect("valid payload");

    container
}

macro_rules! include_mock {
    ($kind:literal, $name:literal) => {
        include_str!(concat!(
            "../../../meta-utils/tests/fixtures/mocks/",
            $kind,
            "/",
            $name,
            ".json"
        ))
    };
}

pub fn create_container() -> Container {
    let mut container = Container::new();

    container.add_variations(
        "test.variation",
        [
            Variation::from("hello world"),
            Variation::from(1234.0),
            Variation::from(1337.0),
        ],
    );
    for json in [
        include_mock!("signatures", "any"),
        include_mock!("signatures", "general"),
        include_mock!("signatures", "string"),
        include_mock!("signatures", "list"),
        include_mock!("signatures", "map"),
        include_mock!("signatures", "sub-string"),
        include_mock!("signatures", "not-searchable"),
    ] {
        container
            .add_signature_json(json)
            .expect("mock signature is valid");
    }

    container.exclude_from_search("not-searchable");
    for (type_name, json) in [
        ("general", include_mock!("descriptions/en", "general")),
        ("string", include_mock!("descriptions/en", "string")),
        ("sub-string", include_mock!("descriptions/en", "sub-string")),
    ] {
        container
            .add_descriptions_json("en", type_name, json)
            .expect("mock descriptions are valid");
    }

    container
}
