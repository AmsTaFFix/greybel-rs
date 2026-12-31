use greybel_bundler::{BuildOptions, BuildOutput, Installer};
use greybel_core::SyntaxFeatures;
use greybel_project::{DiagnosticCode, Manifest, SyntaxFeature};
use greybel_type_analyzer::DiagnosticKind;

use crate::support::schema::collect_member_texts;

#[test]
fn should_name_every_diagnostic_code_of_the_analyzer() {
    let codes: Vec<&str> = DiagnosticKind::ALL.iter().map(|kind| kind.code()).collect();

    assert_eq!(
        collect_member_texts::<DiagnosticCode>(),
        codes,
        "schemas/greybel's DiagnosticCode has other codes than the analyzer"
    );
}

#[test]
fn should_name_every_syntax_feature_of_the_parser() {
    let names: Vec<&str> = SyntaxFeatures::NAMES
        .iter()
        .map(|&(name, _)| name)
        .collect();

    assert_eq!(
        collect_member_texts::<SyntaxFeature>(),
        names,
        "schemas/greybel's SyntaxFeature has other features than the parser"
    );
}

#[test]
fn should_default_to_the_bundlers_ingame_folder_and_character_limits() {
    let build = Manifest::default().build;

    assert_eq!(
        (
            build.ingame_directory.as_str(),
            build.installer.max_chars as usize,
            build.split.active,
            build.split.max_chars as usize
        ),
        (
            BuildOptions::DEFAULT_INGAME_DIRECTORY,
            Installer::DEFAULT_MAX_CHARS,
            false,
            BuildOutput::GAME_FILE_LIMIT
        )
    );
}
