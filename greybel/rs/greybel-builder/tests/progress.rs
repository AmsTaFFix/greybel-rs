use greybel_builder::protocol::{DeployProgress, DeployReport, DeployStage};

fn create_progress(stage: DeployStage) -> DeployProgress<'static> {
    DeployProgress {
        stage,
        count: 0,
        total: 0,
        path: None,
        message: None,
        report: None,
    }
}

#[test]
fn should_describe_a_written_file_with_the_count_of_files() {
    let progress = DeployProgress {
        count: 120,
        total: 250,
        path: Some("/root/app/lib.src".into()),
        ..create_progress(DeployStage::Write)
    };

    assert_eq!(
        progress.to_string(),
        "Writing files in Grey Hack: 120 of 250 (/root/app/lib.src)"
    );
}

#[test]
fn should_describe_each_step_of_the_deploy_script() {
    let descriptions: Vec<String> = [
        create_progress(DeployStage::Allocation),
        DeployProgress {
            count: 22,
            total: 25,
            ..create_progress(DeployStage::Check)
        },
        DeployProgress {
            path: Some("maps/old.txt".into()),
            ..create_progress(DeployStage::Deletion)
        },
        DeployProgress {
            path: Some("/root/app/abc12/main.src".into()),
            ..create_progress(DeployStage::CompilationStart)
        },
        DeployProgress {
            path: Some("/root/app/main".into()),
            ..create_progress(DeployStage::CompilationEnd)
        },
        DeployProgress {
            path: Some("compile".into()),
            message: Some("unexpected keyword 'end' at line 3".into()),
            ..create_progress(DeployStage::Failure)
        },
        DeployProgress {
            report: Some(DeployReport {
                write_count: 3,
                match_count: 22,
                delete_count: 1,
                compile_count: 1,
            }),
            ..create_progress(DeployStage::Completion)
        },
    ]
    .iter()
    .map(ToString::to_string)
    .collect();

    assert_eq!(
        descriptions,
        [
            "Starting the deploy script in Grey Hack",
            "Checked the assets in Grey Hack: 22 of 25 unchanged",
            "Deleted maps/old.txt in Grey Hack",
            "Compiling /root/app/abc12/main.src in Grey Hack",
            "Compiled /root/app/main in Grey Hack",
            "The deploy script's compile failed in Grey Hack: unexpected keyword 'end' at line 3",
            "Deployed into Grey Hack: 3 written, 22 unchanged, 1 deleted, 1 compiled",
        ]
    );
}
