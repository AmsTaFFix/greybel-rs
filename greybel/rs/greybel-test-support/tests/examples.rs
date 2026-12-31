use std::path::{Path, PathBuf};

use greybel_test_support::examples::ExampleFolder;

const OLDER_BUILD: &str = "the builder of an older build";
const THIS_BUILD: &str = "the builder of this build";

fn executable(folder: &Path, program: &str) -> PathBuf {
    folder.join(format!("{program}{}", std::env::consts::EXE_SUFFIX))
}

#[test]
fn should_use_current_build_toolchains_after_process_id_reuse() {
    let parent = std::env::temp_dir().join(format!(
        "greybel-test-support-examples-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);

    let previous_store = parent
        .join("processes")
        .join("examples")
        .join(std::process::id().to_string())
        .join("toolchains")
        .join("0.0.1");
    let build = parent.join("build");

    std::fs::create_dir_all(&previous_store).expect("creates the previous process's store");
    std::fs::write(executable(&previous_store, "greybel-builder"), OLDER_BUILD)
        .expect("writes the older builder");
    std::fs::create_dir_all(&build).expect("creates the build");
    std::fs::write(executable(&build, "greybel-builder"), THIS_BUILD).expect("writes the builder");
    std::fs::write(executable(&build, "example-daemon"), "a daemon").expect("writes the daemon");

    let examples = ExampleFolder::with_executables(
        &parent,
        "examples",
        &["greybel-builder", "example-daemon"]
            .map(|program| (program.to_owned(), executable(&build, program))),
    );
    let store = examples.create_store("0.0.1");

    assert_eq!(
        std::fs::read_to_string(executable(&store.join("0.0.1"), "greybel-builder"))
            .expect("the store has a builder"),
        THIS_BUILD
    );

    let _ = std::fs::remove_dir_all(&parent);
}
