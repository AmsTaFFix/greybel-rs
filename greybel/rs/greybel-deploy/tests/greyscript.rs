use std::path::Path;

use greybel_deploy::{DeployLine, LineError, Progress};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_terminal_extension::{Batch, BatchError};
use greybel_test_support::definition::output_folder::OutputFolder;
use greybel_transpiler::{BuildMode, TranspileOptions, UglifyOptions};
use typedef_schema::{Schema, VersionHistory};

use crate::support::build_with_provider;

const SCRIPT_HEADER: &str =
    "// Generated from script/main.src by greybel-deploy's tests (`reman generate`).\n";
const CODEC: &str = "/script/codec.src";
const MAIN: &str = "/script/main.src";

#[test]
fn should_build_the_deploy_script() {
    let codec = include_str!("../script/codec.src");
    let provider: MemoryProvider = [(CODEC, codec), (MAIN, include_str!("../script/main.src"))]
        .into_iter()
        .collect();
    let options = greybel_bundler::BuildOptions {
        transpile: TranspileOptions {
            mode: BuildMode::Uglify(UglifyOptions::default()),
            ..TranspileOptions::default()
        },
        ..greybel_bundler::BuildOptions::default()
    };
    let output =
        build_with_provider(options, &provider, &[MAIN]).expect("the deploy script builds");
    let output_folder =
        OutputFolder::create_greyscript(Path::new(env!("CARGO_MANIFEST_DIR")), "greybel-deploy");

    output_folder.assert_up_to_date(
        "script/script.src",
        format!("{SCRIPT_HEADER}{}\n", output.files[0].code),
    );
}

#[test]
fn should_write_and_read_the_minor_of_the_deploy_script() {
    let history = VersionHistory::<Schema>::load(&Path::new(env!("SCHEMAS")).join("deploy"))
        .expect("schemas/deploy loads");
    let minor = history.latest().expect("a version").version.minor;
    let newer = Batch::write(minor + 1, &[0, 1], "7,25,2", "");

    assert_eq!(DeployLine::SCHEMA_MINOR, minor);
    assert!(
        include_str!("../script/codec.src").contains(&format!("\nexport MINOR = {minor}\n")),
        "the script's codec has the schema's newest minor"
    );
    assert_eq!(
        DeployLine::read::<Progress>(&newer),
        Err(LineError::Batch(BatchError::Minor {
            minor: u64::from(minor + 1),
            newest: minor
        }))
    );
}
