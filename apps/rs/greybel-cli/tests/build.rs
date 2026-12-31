use crate::support::Project;
use crate::support::build::{MAIN, UTIL};

#[test]
fn should_build_a_file_with_what_it_imports_into_a_build_folder() {
    let project = Project::new(&[("main.src", MAIN), ("lib/util.src", UTIL)]);

    let run = project.run(
        &[
            "build",
            "main.src",
            "out",
            "-vr",
            "NAME=Grey",
            "--no-installer",
            "--no-auto-compile",
        ],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().contains("Build done."), "{run:?}");
    assert_eq!(
        project.read("out/build/main.src"),
        "import_code(\"/root/lib/util.src\")\nprint(greet(\"Ada\"))\nprint(\"Grey\")"
    );
    assert!(
        project
            .read("out/build/lib/util.src")
            .contains("greet=function(name)")
    );
    assert!(
        project
            .read("out/build/.greybel-source-maps.json")
            .contains("lib/util.src"),
        "the build writes the source maps of its files"
    );
}

#[test]
fn should_uglify_and_write_installers_into_the_output_folder_itself() {
    let project = Project::new(&[("main.src", MAIN), ("lib/util.src", UTIL)]);

    let run = project.run(
        &[
            "build",
            "main.src",
            "out",
            "-u",
            "-i",
            "--no-auto-compile",
            "-dbf",
            "-si",
        ],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().is_empty(), "{run:?}");
    assert!(!project.read("out/lib/util.src").contains("greet"));
    assert!(
        project
            .read("out/installer0.src")
            .contains("/root/lib/util.src")
    );
}

#[test]
fn should_remove_the_installers_a_smaller_build_no_longer_has() {
    let large = format!("print(\"{}\")", "a".repeat(20_000));
    let project = Project::new(&[("main.src", large.as_str())]);
    let arguments = [
        "build",
        "main.src",
        "out",
        "-i",
        "--no-auto-compile",
        "-dbf",
        "--max-chars",
        "8000",
    ];

    let first = project.run(&arguments, "");
    let count = (0..)
        .take_while(|number| project.path(format!("out/installer{number}.src")).exists())
        .count();

    std::fs::write(project.path("main.src"), "print(1)").expect("writes");
    std::fs::write(project.path("out/installer9.src"), "print(\"mine\")").expect("writes");

    let second = project.run(&arguments, "");

    assert!(first.success(), "{first:?}");
    assert!(count >= 3, "{first:?}");
    assert!(second.success(), "{second:?}");
    assert!(
        second.stdout().contains(&format!(
            "Removed {} installer script(s) of earlier builds from out.",
            count - 1
        )),
        "{second:?}"
    );
    assert!(project.path("out/installer0.src").exists());
    assert!(!project.path("out/installer1.src").exists());
    assert_eq!(project.read("out/installer9.src"), "print(\"mine\")");
}

#[test]
fn should_build_the_files_a_glob_pattern_matches() {
    let project = Project::new(&[("a.src", "print(1)"), ("b.src", "print(2)"), ("c.txt", "x")]);

    let run = project.run(&["build", "*.src", "."], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(project.read("build/a.src"), "print(1)");
    assert_eq!(project.read("build/b.src"), "print(2)");
}

#[test]
fn should_report_a_syntax_error_where_it_is() {
    let project = Project::new(&[("main.src", "print(1)\nif x then\n")]);

    let run = project.run(&["build", "main.src"], "");

    assert!(!run.success(), "{run:?}");
    assert!(run.stderr().starts_with("Build error: "), "{run:?}");
    assert!(run.stderr().contains("main.src:2:"), "{run:?}");
}

#[test]
fn should_refuse_to_build_a_program_that_imports_greybel_admin() {
    let project = Project::new(&[
        ("main.src", "import_code(\"lib/setup.src\")\nprint(1)"),
        (
            "lib/setup.src",
            "#import admin from \"greybel:admin\"\nadmin.tick(60)",
        ),
    ]);

    let run = project.run(&["build", "main.src", "--installer"], "");

    assert!(!run.success(), "{run:?}");
    assert!(run.stderr().starts_with("Build error: "), "{run:?}");
    assert!(
        run.stderr().contains(
            "setup.src: `greybel:admin` exists only in Greybel's simulator; a build for Grey Hack or a run in the \
             game can't import it."
        ),
        "{run:?}"
    );
    assert!(!project.path("build").exists(), "{run:?}");
}

#[test]
fn should_write_installers_that_compile_the_build_by_default() {
    let project = Project::new(&[("main.src", MAIN), ("lib/util.src", UTIL)]);

    let run = project.run(&["build", "main.src"], "");
    let main = project.read("build/main.src");
    let installer = project.read("build/installer0.src");
    let read_resource = |text: &str| {
        text.split("BUILD_RESOURCE_DESTINATION=\"")
            .nth(1)
            .and_then(|text| text.split('\"').next())
            .expect("the resource destination")
            .to_owned()
    };
    let second_run = project.run(&["build", "main.src"], "");

    assert!(run.success(), "{run:?}");
    assert!(second_run.success(), "{second_run:?}");
    assert!(installer.contains("build("), "{run:?}");
    assert_eq!(project.read("build/main.src"), main, "{second_run:?}");
    assert_eq!(
        read_resource(&project.read("build/installer0.src")),
        read_resource(&installer),
        "{second_run:?}"
    );
}

#[test]
fn should_build_the_entries_of_greybel_json_with_its_settings() {
    let project = Project::new(&[
        ("main.src", "print(#envar NAME)"),
        ("names.env", "NAME=Grey"),
        (
            "greybel.json",
            r#"{
                "entries": ["main.src"],
                "build": {
                    "output": "dist",
                    "mode": "Uglify",
                    "autoCompile": false,
                    "installer": { "active": false },
                    "variables": { "files": ["names.env"], "values": { "OTHER": "x" } }
                }
            }"#,
        ),
    ]);

    let run = project.run(&["build"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(
        project.read("dist/main.src"),
        "globals.I=globals\nprint(\"Grey\")"
    );
    assert!(!project.path("dist/installer0.src").exists());
}

#[test]
fn should_let_options_replace_what_greybel_json_says() {
    let project = Project::new(&[
        ("main.src", "x = 1\nprint(x)"),
        (
            "greybel.json",
            r#"{ "build": { "mode": "Uglify", "installer": { "active": false } } }"#,
        ),
    ]);

    let run = project.run(&["build", "main.src", "-b", "--no-auto-compile"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(project.read("build/main.src"), "x = 1\nprint x");
}

#[test]
fn should_build_with_the_settings_of_a_profile() {
    let project = Project::new(&[
        ("main.src", "x = 1\nprint(x)"),
        (
            "greybel.json",
            r#"{
                "build": { "autoCompile": false, "installer": { "active": false } },
                "profiles": {
                    "release": { "build": { "mode": "Uglify" } },
                    "pretty": { "extends": "release", "build": { "mode": "Beautify" } }
                }
            }"#,
        ),
    ]);

    let release = project.run(&["build", "main.src", "--profile", "release"], "");

    assert!(release.success(), "{release:?}");
    assert_eq!(
        project.read("build/main.src"),
        "globals.I=globals\nJ=1\nprint(J)"
    );

    let pretty = project.run(&["build", "main.src", "--profile", "pretty"], "");

    assert!(pretty.success(), "{pretty:?}");
    assert_eq!(project.read("build/main.src"), "x = 1\nprint x");

    let staging = project.run(&["build", "main.src", "--profile", "staging"], "");

    assert!(!staging.success(), "{staging:?}");
    assert!(
        staging
            .stderr()
            .contains("the project has no profile \"staging\""),
        "{staging:?}"
    );
}

#[test]
fn should_report_a_greybel_json_it_cant_read() {
    let project = Project::new(&[
        ("main.src", "print(1)"),
        ("greybel.json", r#"{ "mode": 1 }"#),
    ]);

    let run = project.run(&["build", "main.src"], "");

    assert!(!run.success(), "{run:?}");
    assert!(run.stderr().starts_with("Project error: "), "{run:?}");
    assert!(
        run.stderr().contains(
            "greybel.json: `mode` at line 1, column 3: `mode` isn't a field of `Manifest`"
        ),
        "{run:?}"
    );
}
