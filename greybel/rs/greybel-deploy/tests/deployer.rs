use std::cell::RefCell;

use greybel_deploy::{
    Command, DeployFailure, DeployFile, DeployInput, DeployLine, DeployPlan, DeployReport,
    DeployScript, DeployStep, DeployTarget, Deployer, Progress, Response, TargetFailure,
};
use greybel_test_support::future::block_on;

use crate::support::deploy::{create_bundle, describe};

#[derive(Default)]
struct TargetDouble {
    lines: Vec<String>,
    failure_kind: Option<&'static str>,
    prompt_limit: Option<usize>,
    prompt_after_end: bool,
    message: Option<String>,
    disconnects: bool,
    record: RefCell<TargetRecord>,
}

#[derive(Default)]
struct TargetRecord {
    script: String,
    arguments: Vec<String>,
    title: Option<String>,
    prompts: Vec<String>,
    inputs: Vec<String>,
    batches: Vec<Vec<Command>>,
}

impl DeployTarget for TargetDouble {
    const DISPLAY_NAME: &str = "Grey Hack";

    async fn run(
        &self,
        script: &str,
        arguments: &[String],
        title: Option<&str>,
        input: &DeployInput,
        mut on_line: impl FnMut(&str),
    ) -> Result<Option<String>, TargetFailure> {
        let mut record = self.record.borrow_mut();
        let mut prompt = DeployLine::encode::<Response>(&[]);
        let mut has_end = false;

        script.clone_into(&mut record.script);
        arguments.clone_into(&mut record.arguments);
        record.title = title.map(str::to_owned);

        for line in &self.lines {
            on_line(line);
        }

        for _ in 0..self.prompt_limit.unwrap_or(usize::MAX) {
            if has_end && !self.prompt_after_end {
                break;
            }

            record.prompts.push(prompt.clone());

            let Ok(line) = input.respond(&prompt) else {
                return Ok(Some("the hook stopped the script".to_owned()));
            };

            record.inputs.push(line.clone());

            if line.is_empty() {
                has_end = true;

                continue;
            }

            let commands = DeployLine::read::<Command>(&line).expect("the session's line decodes");

            prompt = DeployLine::encode(&self.respond(&commands));
            record.batches.push(commands);
        }

        if self.disconnects {
            return Err(TargetFailure::Disconnect);
        }

        Ok(self.message.clone())
    }
}

impl TargetDouble {
    fn respond(&self, commands: &[Command]) -> Vec<Response> {
        let mut has_failure = false;

        commands
            .iter()
            .map(|command| {
                let (kind, response) = match command {
                    Command::Check { files, .. } => (
                        "check",
                        Response::Check {
                            changes: (0..u32::try_from(files.len()).expect("a count")).collect(),
                            deletions: Vec::new(),
                        },
                    ),
                    Command::Write { .. } => ("write", Response::Write),
                    Command::Compile { entry, .. } => (
                        "compile",
                        Response::Compile {
                            path: entry.trim_end_matches(".src").to_owned(),
                        },
                    ),
                    Command::Cleanup => ("cleanup", Response::Cleanup),
                    Command::Finish { .. } => ("finish", Response::Finish),
                    Command::Plan { .. } => ("plan", Response::Plan),
                };

                if has_failure {
                    return Response::Skip;
                }

                if self.failure_kind == Some(kind) {
                    has_failure = true;

                    return Response::Failure {
                        message: "refused".to_owned(),
                    };
                }

                response
            })
            .collect()
    }
}

fn create_plan() -> DeployPlan {
    DeployPlan {
        title: Some("project".to_owned()),
        files: ["/root/a.src", "/root/b.src"]
            .iter()
            .map(|path| DeployFile {
                path: (*path).to_owned(),
                content: "print 1".to_owned(),
                is_temporary: false,
            })
            .collect(),
        ..DeployPlan::default()
    }
}

fn encode_progress(progress: Progress) -> String {
    DeployLine::encode(&[progress])
}

fn deploy(target: &TargetDouble) -> (Result<DeployReport, DeployFailure>, Vec<DeployStep>) {
    deploy_plan(create_plan(), target)
}

fn deploy_plan(
    plan: DeployPlan,
    target: &TargetDouble,
) -> (Result<DeployReport, DeployFailure>, Vec<DeployStep>) {
    let mut steps = Vec::new();
    let result = block_on(Deployer::deploy(plan, target, |step| {
        steps.push(step);
    }));

    (result, steps)
}

#[test]
fn should_run_the_script_with_the_session_arguments_under_the_plan_title() {
    let target = TargetDouble::default();

    let (result, _) = deploy(&target);
    let record = target.record.into_inner();

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(record.script, DeployScript::CODE);
    assert_eq!(record.arguments, Vec::<String>::new());
    assert_eq!(record.title.as_deref(), Some("project"));
}

#[test]
fn should_send_each_prompt_to_the_session_in_order() {
    let target = TargetDouble::default();

    let (result, _) = deploy(&target);
    let record = target.record.into_inner();

    assert_eq!(
        describe(&record.batches),
        [vec![
            "plan 2 0",
            "write /root/a.src",
            "write /root/b.src",
            "finish "
        ]]
    );
    assert_eq!(
        record.prompts,
        [
            DeployLine::encode::<Response>(&[]),
            DeployLine::encode(&[
                Response::Plan,
                Response::Write,
                Response::Write,
                Response::Finish
            ]),
        ]
    );
    assert_eq!(record.inputs.last().map(String::as_str), Some(""));
    assert_eq!(
        result.ok(),
        Some(DeployReport {
            write_count: 2,
            ..DeployReport::default()
        })
    );
}

#[test]
fn should_count_writes_in_the_progress_steps() {
    let write = |path: &str| Progress::Write {
        path: path.to_owned(),
        character_count: 7,
    };
    let target = TargetDouble {
        lines: vec![
            encode_progress(write("/root/a.src")),
            encode_progress(Progress::Plan {
                write_count: 2,
                compile_count: 0,
            }),
            "a line without progress".to_owned(),
            DeployLine::encode(&[write("/root/b.src"), write("/root/c.src")]),
        ],
        ..TargetDouble::default()
    };

    let (_, steps) = deploy(&target);

    assert_eq!(
        steps
            .iter()
            .map(|step| (step.write_count, step.write_total))
            .collect::<Vec<_>>(),
        [(1, 0), (1, 2), (2, 2), (3, 2)]
    );
    assert_eq!(steps[3].progress, write("/root/c.src"));
}

#[test]
fn should_report_the_failure_message_of_the_script() {
    let target = TargetDouble {
        message: Some("Unknown error".to_owned()),
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Grey Hack deploy failed: Unknown error".to_owned())
    );
}

#[test]
fn should_report_a_command_the_script_couldnt_run() {
    let target = TargetDouble {
        failure_kind: Some("write"),
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);
    let record = target.record.into_inner();

    assert_eq!(describe(&record.batches)[1], ["finish "]);
    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Grey Hack deploy failed: Writing /root/a.src failed: refused".to_owned())
    );
}

#[test]
fn should_report_a_session_failure_before_the_script_message() {
    let target = TargetDouble {
        prompt_after_end: true,
        prompt_limit: Some(3),
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Grey Hack deploy failed: the deploy session is over".to_owned())
    );
}

#[test]
fn should_report_a_script_that_stops_before_its_end() {
    let target = TargetDouble {
        prompt_limit: Some(1),
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Grey Hack deploy failed: the deploy script stopped before its end".to_owned())
    );
}

#[test]
fn should_report_the_progress_failure_of_a_script_that_ends_before_its_first_prompt() {
    let target = TargetDouble {
        lines: vec![encode_progress(Progress::Failure {
            command: "arguments".to_owned(),
            reason: "unknown argument --x=1".to_owned(),
        })],
        prompt_limit: Some(0),
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Grey Hack deploy failed: arguments failed: unknown argument --x=1".to_owned())
    );
}

#[test]
fn should_report_a_disconnect_of_the_target() {
    let target = TargetDouble {
        prompt_limit: Some(1),
        disconnects: true,
        ..TargetDouble::default()
    };

    let (result, _) = deploy(&target);

    assert!(
        matches!(result, Err(DeployFailure::Disconnect)),
        "{result:?}"
    );
}

#[test]
fn should_name_the_asset_folder_in_a_failure_of_a_plan_with_only_assets() {
    let target = TargetDouble {
        failure_kind: Some("write"),
        ..TargetDouble::default()
    };
    let plan = DeployPlan {
        assets: Some(create_bundle(&[("a.txt", "a")])),
        ..DeployPlan::default()
    };

    let (result, _) = deploy_plan(plan, &target);

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err(
            "Grey Hack couldn't write the assets to /root/assets: Writing /root/assets/a.txt failed: refused"
                .to_owned()
        )
    );
}

#[test]
fn should_name_the_target_in_a_failure() {
    struct WorldDouble(TargetDouble);

    impl DeployTarget for WorldDouble {
        const DISPLAY_NAME: &str = "Greybel";

        async fn run(
            &self,
            script: &str,
            arguments: &[String],
            title: Option<&str>,
            input: &DeployInput,
            on_line: impl FnMut(&str),
        ) -> Result<Option<String>, TargetFailure> {
            self.0.run(script, arguments, title, input, on_line).await
        }
    }

    let target = WorldDouble(TargetDouble {
        message: Some("Unknown error".to_owned()),
        ..TargetDouble::default()
    });
    let plan = DeployPlan {
        assets: Some(create_bundle(&[("a.txt", "a")])),
        ..DeployPlan::default()
    };

    let result = block_on(Deployer::deploy(plan, &target, |_| {}));

    assert_eq!(
        result.map_err(|failure| failure.to_string()),
        Err("Greybel couldn't write the assets to /root/assets: Unknown error".to_owned())
    );
}
