use greybel_deploy::{
    Command, DeployError, DeployFile, DeployLine, DeployPlan, DeployReport, DeployScript,
    DeploySession, Progress, Response,
};

use crate::support::deploy::{DeployFixture, ScriptDouble, create_bundle, describe};
use crate::support::{build, create_auto_compile_options, create_options, parse_errors};

#[test]
fn should_write_the_files_of_a_build_without_auto_compile() {
    let mut session = DeploySession::new(
        DeployPlan::from_output(&build(create_options()), None).expect("a plan"),
    );
    let mut script = ScriptDouble::default();

    script.run(&mut session);

    assert_eq!(
        describe(&script.batches),
        [vec![
            "plan 2 0",
            "write /root/main.src",
            "write /root/lib/tool.src",
            "finish "
        ]]
    );
    assert_eq!(
        session.into_report(),
        Ok(DeployReport {
            write_count: 2,
            ..DeployReport::default()
        })
    );
}

#[test]
fn should_compile_temporary_sources_and_delete_them_with_auto_compile() {
    let output = build(create_auto_compile_options(true));
    let resources = output.destination.resources.clone();
    let mut session = DeploySession::new(DeployPlan::from_output(&output, None).expect("a plan"));
    let mut script = ScriptDouble::default();

    script.run(&mut session);

    assert_eq!(
        describe(&script.batches),
        [vec![
            "plan 2 1".to_owned(),
            "write main.src (temporary)".to_owned(),
            "write lib/tool.src (temporary)".to_owned(),
            format!("compile {resources}/main.src /root true"),
            "cleanup".to_owned(),
            "finish ".to_owned(),
        ]]
    );
    assert_eq!(
        session.into_report().map(|report| report.programs),
        Ok(vec!["/root/main".to_owned()])
    );
}

#[test]
fn should_write_only_the_assets_a_check_finds_changed() {
    let assets = create_bundle(&[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")]);
    let mut session = DeploySession::new(DeployPlan {
        assets: Some(assets),
        ..DeployPlan::default()
    });
    let mut script = ScriptDouble {
        differences: vec![1],
        deletions: vec!["old.txt".to_owned()],
        ..ScriptDouble::default()
    };

    script.run(&mut session);

    assert_eq!(
        describe(&script.batches),
        [
            vec!["check /root/assets 3"],
            vec![
                "plan 1 0",
                "write /root/assets/b.txt",
                "finish /root/assets"
            ]
        ]
    );
    assert_eq!(
        session.into_report(),
        Ok(DeployReport {
            write_count: 1,
            match_count: 2,
            deletions: vec!["old.txt".to_owned()],
            programs: Vec::new(),
        })
    );
}

#[test]
fn should_delete_the_temporary_folder_after_a_failed_compile() {
    let output = build(create_auto_compile_options(false));
    let mut session = DeploySession::new(DeployPlan::from_output(&output, None).expect("a plan"));
    let mut script = ScriptDouble {
        failure_kind: Some("compile"),
        ..ScriptDouble::default()
    };

    script.run(&mut session);

    assert_eq!(
        describe(&script.batches).last().cloned(),
        Some(vec!["cleanup".to_owned(), "finish ".to_owned()])
    );
    assert_eq!(
        session.into_report(),
        Err(DeployError::Command {
            action: format!("Compiling {}/main.src", output.destination.resources),
            message: "refused".to_owned(),
        })
    );
}

#[test]
fn should_send_a_line_over_the_part_limit_in_parts() {
    let content = "\u{4000}".repeat(150_000);
    let files = (0..6)
        .map(|index| DeployFile {
            path: format!("/root/art/{index}.txt"),
            content: content.clone(),
            is_temporary: false,
        })
        .collect();
    let mut session = DeploySession::new(DeployPlan {
        files,
        ..DeployPlan::default()
    });
    let mut script = ScriptDouble::default();

    script.run(&mut session);

    let sizes: Vec<usize> = script.batches.iter().map(Vec::len).collect();

    assert!(
        script
            .inputs
            .iter()
            .all(|input| input.len() <= DeployLine::PART_LIMIT)
    );
    assert_eq!(sizes, [5, 3]);
    assert_eq!(
        session.into_report().map(|report| report.write_count),
        Ok(6)
    );
}

#[test]
fn should_split_a_line_into_marked_parts() {
    let line = format!("+{}", "\u{4000}".repeat(1_000_000));
    let parts = DeployLine::split(&line);

    assert_eq!(parts.len(), 2);
    assert!(parts[0].starts_with(DeployLine::PART) && parts[1].starts_with(DeployLine::LAST_PART));
    assert!(
        parts
            .iter()
            .all(|part| part.len() <= DeployLine::PART_LIMIT)
    );
    assert_eq!(
        parts.iter().map(|part| &part[1..]).collect::<String>(),
        line
    );
}

#[test]
fn should_parse_the_deploy_script_within_grey_hacks_file_limit() {
    assert!(DeployScript::CODE.len() <= 160_000);
    assert!(!DeployScript::CODE.contains('$'));
    assert_eq!(parse_errors(DeployScript::CODE), None);
}

#[test]
fn should_pass_the_temporary_folder_and_the_record_name_as_arguments() {
    let assets = create_bundle(&[("pal.txt", "ff0000")]);
    let with_assets = DeploySession::new(DeployPlan {
        assets: Some(assets.clone()),
        temporary_folder: Some("/root/build/x1".to_owned()),
        ..DeployPlan::default()
    });

    assert_eq!(
        with_assets.arguments(),
        [
            "--temporary-folder=/root/build/x1".to_owned(),
            format!("--record={}", assets.record_name())
        ]
    );
    assert_eq!(
        DeploySession::new(DeployPlan::default()).arguments(),
        Vec::<String>::new()
    );
    assert_eq!(
        DeployScript::create_arguments(Some(""), None),
        Vec::<String>::new()
    );
}

#[test]
fn should_encode_the_fixture_lines_and_decode_them() {
    let mut fixture = DeployFixture::read();

    for (index, case) in fixture.cases("batches").to_vec().iter().enumerate() {
        let commands: Vec<Command> = DeployFixture::decode_json(&case["commands"]);
        let line = DeployLine::encode(&commands);

        assert_eq!(DeployLine::read::<Command>(&line), Ok(commands));
        fixture.set_line("batches", index, &line);
    }

    for (index, case) in fixture.cases("responses").to_vec().iter().enumerate() {
        let responses: Vec<Response> = DeployFixture::decode_json(&case["responses"]);
        let line = DeployLine::encode(&responses);

        assert_eq!(DeployLine::read::<Response>(&line), Ok(responses));
        fixture.set_line("responses", index, &line);
    }

    for (index, case) in fixture.cases("progress").to_vec().iter().enumerate() {
        let step: Progress = DeployFixture::decode_json(&case["progress"]);
        let line = DeployLine::encode(std::slice::from_ref(&step));

        assert_eq!(DeployLine::read::<Progress>(&line), Ok(vec![step]));
        fixture.set_line("progress", index, &line);
    }

    fixture.verify();
}
