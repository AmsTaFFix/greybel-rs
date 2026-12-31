use greybel_bundler::BuildOutput;
use greybel_deploy::DeployPlan;
use greybel_documents::Uri;

use crate::support::{build, create_options};

fn parse(uri: &str) -> Uri {
    Uri::parse(uri).expect("a file URI")
}

#[test]
fn should_title_a_plan_with_the_root_folder_name() {
    let plan = DeployPlan::default().with_title(
        Some(&parse("file:///work/project")),
        Some(&parse("file:///work/project/src/main.src")),
    );

    assert_eq!(plan.title.as_deref(), Some("project"));
}

#[test]
fn should_title_a_plan_without_a_root_with_the_entry_name() {
    let plan =
        DeployPlan::default().with_title(None, Some(&parse("file:///work/project/main.src")));

    assert_eq!(plan.title.as_deref(), Some("main.src"));
}

#[test]
fn should_refuse_a_build_with_a_file_over_the_game_limit() {
    let mut output = build(create_options());

    output.files[0].code = "x".repeat(BuildOutput::GAME_FILE_LIMIT + 1);

    let violation = DeployPlan::from_output(&output, None).expect_err("an oversized file");

    assert!(
        violation.to_string().contains("Grey Hack saves at most"),
        "{violation}"
    );
}
