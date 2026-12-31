use std::collections::{HashMap, HashSet};

use greybel_core::SyntaxFeatures;
use greybel_project::{BuildMode, Indentation, Manifest};
use greybel_type_analyzer::{DiagnosticKind, Severity};

#[test]
fn should_read_an_empty_greybel_json_as_the_defaults() {
    let manifest = Manifest::parse("{}").expect("a manifest");

    assert_eq!(manifest, Manifest::default());
    assert_eq!(manifest.source.extensions, ["src", "gs", "ms"]);
    assert_eq!(manifest.build.ingame_directory, "/root/");
    assert_eq!(manifest.build.installer.max_chars, 160_000);
    assert!(manifest.build.installer.active && manifest.build.auto_compile);
    assert_eq!(manifest.build.variables.files, [".env"]);
    assert_eq!(manifest.run.seed, "test");
    assert_eq!(manifest.run.program_name, "myprogram");
    assert_eq!(manifest.run.key_release_delay, 300);
}

#[test]
fn should_keep_the_defaults_a_greybel_json_leaves_out() {
    let manifest = Manifest::parse(
        r#"{
            "format": { "indentation": "Whitespace" },
            "build": { "mode": "Beautify", "installer": { "active": false } }
        }"#,
    )
    .expect("a manifest");

    assert_eq!(manifest.source.format.indentation, Indentation::Whitespace);
    assert_eq!(manifest.source.format.indentation_spaces, 2);
    assert_eq!(manifest.build.mode, BuildMode::Beautify);
    assert!(!manifest.build.installer.active);
    assert_eq!(manifest.build.installer.max_chars, 160_000);
}

#[test]
fn should_refuse_a_setting_it_doesnt_have() {
    let error =
        Manifest::parse(r#"{ "build": { "installers": {} } }"#).expect_err("an unknown setting");

    assert_eq!(
        error.to_string(),
        "`build.installers` at line 1, column 14: `installers` isn't a field of `BuildSettings`"
    );
}

#[test]
fn should_accept_a_schema_address_that_editors_read() {
    let manifest =
        Manifest::parse(r#"{ "$schema": "./greybel.schema.json" }"#).expect("a manifest");

    assert_eq!(manifest.schema.as_deref(), Some("./greybel.schema.json"));
}

#[test]
fn should_read_extensions_without_their_dots() {
    let manifest =
        Manifest::parse(r#"{ "extensions": [".src", " gs ", ""] }"#).expect("a manifest");

    assert_eq!(manifest.source.extensions, ["src", "gs"]);
}

#[test]
fn should_read_an_empty_output_name_as_none() {
    let manifest = Manifest::parse(r#"{ "build": { "outputName": "" } }"#).expect("a manifest");

    assert_eq!(manifest.build.output_name, None);
}

#[test]
fn should_turn_diagnostic_levels_into_the_analyzers_options() {
    let manifest = Manifest::parse(
        r#"{
            "diagnostics": {
                "used-before-defined": "off",
                "shadowing": "error",
                "call-signature-mismatch": "warning"
            }
        }"#,
    )
    .expect("a manifest");

    let options = manifest.source.diagnostic_options();
    let defaults = Manifest::default().source.diagnostic_options();

    assert_eq!(
        options.disabled_kinds,
        HashSet::from([DiagnosticKind::UseBeforeDefinition])
    );
    assert_eq!(
        options.severity_overrides,
        HashMap::from([
            (DiagnosticKind::Shadow, Severity::Error),
            (DiagnosticKind::CallSignatureMismatch, Severity::Warning),
        ])
    );
    assert!(
        defaults.disabled_kinds.is_empty(),
        "{:?}",
        defaults.disabled_kinds
    );
}

#[test]
fn should_read_syntax_features_turned_off() {
    let manifest = Manifest::parse(r#"{ "syntax": { "ternary": false, "classes": true } }"#)
        .expect("a manifest");

    let features = manifest.source.syntax_settings().features();

    assert!(!features.contains(SyntaxFeatures::TERNARY));
    assert!(features.contains(SyntaxFeatures::CLASSES));
    assert_eq!(
        manifest.source.syntax_settings().inactive_feature_names(),
        Some(vec!["ternary".to_owned()])
    );
    assert_eq!(
        Manifest::default()
            .source
            .syntax_settings()
            .inactive_feature_names(),
        None
    );
}

#[test]
fn should_reject_what_the_schema_rejects_beyond_the_types() {
    let error = |text: &str| {
        Manifest::parse(text)
            .expect_err("a rejected greybel.json")
            .to_string()
    };

    assert_eq!(
        [
            error(r#"{ "diagnostics": { "not-a-code": "error" } }"#),
            error(r#"{ "syntax": { "not-a-feature": false } }"#),
            error(r#"{ "build": { "installer": { "maxChars": 500 } } }"#),
            error(
                r#"{ "profiles": { "a": { "build": { "installer": { "maxChars": 200000 } } } } }"#
            ),
            error(r#"{ "format": { "indentationSpaces": 0 } }"#),
        ],
        [
            "`diagnostics.not-a-code` at line 1, column 20: `not-a-code` isn't a member of `DiagnosticCode`",
            "`syntax.not-a-feature` at line 1, column 15: `not-a-feature` isn't a member of `SyntaxFeature`",
            "`build.installer.maxChars` at line 1, column 41: below the minimum of 1000",
            "`profiles.a.build.installer.maxChars` at line 1, column 62: above the maximum of 160000",
            "`format.indentationSpaces` at line 1, column 36: below the minimum of 1",
        ]
    );
}
