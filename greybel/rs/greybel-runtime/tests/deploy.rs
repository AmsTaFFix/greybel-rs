use std::borrow::Cow;
use std::fmt::Write as _;

use greybel_deploy::{AssetHash, Command, DeployLine, DeployScript, DeploySession};

use crate::support::asset_deploy::create_root_environment;
use crate::support::deploy_fixture::{CODEC, CODEC_URI, DeployFixture};
use crate::support::editor::{Exit, Launch};
use crate::support::{Harness, MAIN, create_mock_launch};

fn run(program: &str) -> String {
    let mut harness = Harness::new(&[(MAIN, program), (CODEC_URI, CODEC)]);
    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));

    harness.terminal.print_log.borrow().join("\n")
}

const LINE: &str = "create_line = function(values)
\tnumbers = []
\tstrings = []
\tfor value in values
\t\tnumbers.push(value[0])
\t\tstrings.push(value[1])
\tend for
\treturn char(27) + \"]gb;\" + [codec.MINOR, 0, values.len].join(\",\") + \"|\" + numbers.join(\",\") + \"|\" + strings.join(\"\") + char(7)
end function
";

#[test]
fn should_decode_the_fixture_commands_in_greyscript() {
    let fixture = DeployFixture::read();
    let cases = fixture.cases("batches");
    let mut program = format!("#import codec from \"codec.src\"\n{}", DeployFixture::DUMP);

    for case in cases {
        let line = case["line"].as_str().expect("a line");
        let body = &line["\u{1b}]gb;".len()..line.len() - 1];

        let _ = writeln!(
            program,
            "print(dump(codec.decode_command({})))",
            DeployFixture::to_greyscript(body)
        );
    }

    let reference: Vec<String> = cases
        .iter()
        .map(|case| DeployFixture::dump(&case["commands"]))
        .collect();

    assert_eq!(run(&program), reference.join("\n"));
}

#[test]
fn should_encode_the_fixture_responses_and_progress_in_greyscript() {
    let fixture = DeployFixture::read();
    let mut program = format!("#import codec from \"codec.src\"\n{LINE}");
    let mut reference = Vec::new();

    for case in fixture.cases("responses") {
        let calls: Vec<String> = case["greyscript"]
            .as_array()
            .expect("calls")
            .iter()
            .map(|call| format!("codec.{}", call.as_str().expect("a call")))
            .collect();

        let _ = writeln!(program, "print(create_line([{}]))", calls.join(", "));

        reference.push(case["line"].as_str().expect("a line").to_owned());
    }

    for case in fixture.cases("progress") {
        let _ = writeln!(
            program,
            "print(create_line([codec.{}]))",
            case["greyscript"].as_str().expect("a call")
        );

        reference.push(case["line"].as_str().expect("a line").to_owned());
    }

    assert_eq!(run(&program), reference.join("\n"));
}

fn run_script(harness: &mut Harness, arguments: &[&str], batches: &[Vec<Command>]) -> String {
    let mut lines = harness.terminal.lines.borrow_mut();

    lines.clear();
    lines.extend(batches.iter().map(|batch| DeployLine::encode(batch)));
    // Greybel ends a failed session with `Finish`, and the script reads one more input after `Finish`.
    lines.push_back(DeployLine::encode(&[create_finish("")]));
    lines.push_back(String::new());
    drop(lines);
    harness.terminal.print_log.borrow_mut().clear();

    let launch = harness.send_launch(&Launch {
        environment: create_root_environment(),
        params: Cow::Owned(
            arguments
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect(),
        ),
        // The terminal extension would take the script's prompts for its own command lines.
        features: Some(Vec::new().into()),
        ..create_mock_launch(false, false)
    });
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));

    harness
        .terminal
        .print_log
        .borrow()
        .iter()
        .flat_map(|text| text.split('\n'))
        .filter(|line| !line.starts_with('\u{1b}'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn create_write(path: &str, is_temporary: bool) -> Command {
    Command::Write {
        path: path.to_owned(),
        content: "a".to_owned(),
        is_temporary,
    }
}

fn create_check(files: &[&str]) -> Command {
    Command::Check {
        folder: "/root/assets".to_owned(),
        files: files
            .iter()
            .map(|path| AssetHash {
                path: (*path).to_owned(),
                md5: DeploySession::hash("a"),
            })
            .collect(),
    }
}

fn create_finish(folder: &str) -> Command {
    Command::Finish {
        folder: folder.to_owned(),
    }
}

fn create_script_harness() -> Harness {
    Harness::with_shared_world(&[(MAIN, DeployScript::CODE)])
}

#[test]
fn should_run_the_deploy_script_without_arguments() {
    let mut harness = create_script_harness();
    let batches = [vec![
        create_write("/root/out/a.txt", false),
        create_finish(""),
    ]];

    let output = run_script(&mut harness, &[], &batches);

    assert!(
        output.contains("written /root/out/a.txt\ndone: 1 written"),
        "{output}"
    );
}

#[test]
fn should_write_temporary_files_into_the_temporary_folder_argument() {
    let mut harness = create_script_harness();
    let batches = [vec![
        create_write("a.src", true),
        Command::Cleanup,
        create_finish(""),
    ]];

    let with = run_script(&mut harness, &["--temporary-folder=/root/tmp1"], &batches);
    let without = run_script(&mut harness, &[], &batches);

    assert!(with.contains("written /root/tmp1/a.src"), "{with}");
    assert!(
        without.contains("write failed: no --temporary-folder argument"),
        "{without}"
    );
}

#[test]
fn should_keep_the_asset_record_named_by_the_record_argument() {
    let mut harness = create_script_harness();
    let record = "--record=.greybel-assets-t1";
    let first = [
        vec![create_check(&["a.txt"])],
        vec![
            create_write("/root/assets/a.txt", false),
            create_finish("/root/assets"),
        ],
    ];
    let second = [vec![create_check(&[])], vec![create_finish("/root/assets")]];

    let written = run_script(&mut harness, &[record], &first);
    let other_record = run_script(&mut harness, &["--record=.greybel-assets-t2"], &second);
    let same_record = run_script(&mut harness, &[record], &second);
    let without = run_script(&mut harness, &[], &second);

    assert!(written.contains("done: 1 written"), "{written}");
    assert!(other_record.contains(" 0 deleted"), "{other_record}");
    assert!(
        same_record.contains("deleted /root/assets/a.txt"),
        "{same_record}"
    );
    assert!(
        without.contains("check failed: no --record argument"),
        "{without}"
    );
}

#[test]
fn should_end_the_deploy_script_at_an_invalid_argument() {
    let mut harness = create_script_harness();
    let batches = [vec![create_finish("")]];

    let outputs: Vec<String> = [
        &["--temporary-folder=/t", "--x=1"][..],
        &["--record="],
        &["record"],
    ]
    .iter()
    .map(|arguments| run_script(&mut harness, arguments, &batches))
    .collect();

    assert_eq!(
        outputs,
        [
            "arguments failed: unknown argument --x=1",
            "arguments failed: the argument --record= has no value",
            "arguments failed: unknown argument record",
        ]
    );
}
