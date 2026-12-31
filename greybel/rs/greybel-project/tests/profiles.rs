use greybel_documents::Uri;
use greybel_project::{BuildMode, OpenOptions, Project};

use crate::support::profiles::{PROFILES, open_project, open_project_with_profile};

#[test]
fn should_merge_a_profile_into_the_settings_it_changes() {
    let manifest = open_project_with_profile(PROFILES, Some("release"))
        .expect("the release profile")
        .manifest;

    assert_eq!(manifest.build.mode, BuildMode::Uglify);
    assert_eq!(manifest.build.excluded_namespaces, ["c"]);
    assert!(!manifest.build.installer.active);
    assert_eq!(manifest.build.installer.max_chars, 1000);
    assert_eq!(manifest.run.seed, "base");
}

#[test]
fn should_apply_the_profiles_a_profile_extends_first() {
    let manifest = open_project(PROFILES)
        .expect("a project")
        .manifest
        .with_profile("ingame")
        .expect("the ingame profile");

    assert_eq!(manifest.build.mode, BuildMode::Uglify);
    assert!(manifest.build.obfuscation);
    assert!(!manifest.build.installer.active);
}

#[test]
fn should_merge_the_values_of_maps_key_by_key() {
    let manifest = open_project(PROFILES)
        .expect("a project")
        .manifest
        .with_profile("debug")
        .expect("the debug profile");

    assert_eq!(manifest.run.seed, "debug");
    assert_eq!(
        manifest.run.variables.values,
        [
            ("A".to_owned(), "1".to_owned()),
            ("B".to_owned(), "2".to_owned())
        ]
        .into()
    );
}

#[test]
fn should_keep_the_base_settings_without_a_profile() {
    let base = open_project(PROFILES).expect("a project");

    assert_eq!(base.manifest.build.mode, BuildMode::Default);
    assert_eq!(base.manifest.run.seed, "base");
}

#[test]
fn should_refuse_a_profile_the_project_doesnt_have() {
    let error =
        open_project_with_profile(PROFILES, Some("staging")).expect_err("no staging profile");

    assert_eq!(
        error,
        "file:///work/greybel.json: the project has no profile \"staging\""
    );
    assert_eq!(
        Project::open(
            &Uri::file("/work/main.src"),
            OpenOptions {
                folder: &Uri::file("/work"),
                profile: Some("release"),
                read: |_: &Uri| None,
            },
        )
        .expect_err("no profiles")
        .to_string(),
        "the defaults (no greybel.json): the project has no profile \"release\""
    );
}

#[test]
fn should_refuse_profiles_extending_each_other_when_read() {
    let error =
        open_project(r#"{ "profiles": { "a": { "extends": "b" }, "b": { "extends": "a" } } }"#)
            .expect_err("a cycle");

    assert_eq!(
        error,
        "file:///work/greybel.json: the profiles extend each other in a cycle: a -> b -> a"
    );
    assert_eq!(
        open_project(r#"{ "profiles": { "a": { "extends": "missing" } } }"#)
            .expect_err("an unknown profile"),
        "file:///work/greybel.json: the project has no profile \"missing\""
    );
}

#[test]
fn should_refuse_a_profile_with_a_setting_build_doesnt_have_when_read() {
    let error = open_project(r#"{ "profiles": { "fast": { "build": { "speed": 1 } } } }"#)
        .expect_err("an unknown setting");

    assert_eq!(
        [
            error,
            open_project(r#"{ "profiles": { "fast": { "format": {} } } }"#)
                .expect_err("only build and run"),
        ],
        [
            "file:///work/greybel.json: `profiles.fast.build.speed` at line 1, column 38: `speed` isn't a field of `BuildSettings`",
            "file:///work/greybel.json: `profiles.fast.format` at line 1, column 27: `format` isn't a field of `Profile`",
        ]
    );
}
