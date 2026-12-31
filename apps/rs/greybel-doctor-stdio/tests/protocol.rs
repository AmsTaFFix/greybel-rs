use std::cell::RefCell;
use std::rc::Rc;

use duplex_transport::Error;
use greybel_doctor::schema::{CheckId, CheckState, DoctorReport, Fix};
use greyhack_setup::schema::StatusReport;

use crate::support::protocol::{
    ApplyFix, ChangeGame, Check, DescribeGame, DoctorFailure, GameChange, Progress,
};
use crate::support::{DoctorConnection, FakeGame, TestDaemon};

fn find_check(report: &DoctorReport, id: CheckId) -> &greybel_doctor::schema::Check {
    report
        .checks
        .iter()
        .find(|check| check.id == id)
        .unwrap_or_else(|| panic!("the report has {id:?}: {report:#?}"))
}

fn run_local<F: Future<Output = ()>>(test: impl FnOnce() -> F) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    tokio::task::LocalSet::new().block_on(&runtime, test());
}

impl DoctorConnection {
    fn record_progress(&self) -> Rc<RefCell<Vec<String>>> {
        let texts = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&texts);

        self.editor.subscribe::<Progress>(move |progress, _next| {
            sink.borrow_mut().push(progress.text.to_owned());
        });

        texts
    }
}

#[test]
fn should_check_and_apply_a_fix_of_the_report_in_the_program_the_daemon_starts() {
    run_local(|| async {
        let daemon = TestDaemon::start().await;
        let game = FakeGame::new(&daemon);
        let doctor = daemon.start_doctor().await;
        let context = daemon.create_context(&game.folder);
        let report = doctor
            .editor
            .send(&Check {
                context: context.clone(),
            })
            .expect("the request is sent")
            .await
            .expect("the doctor checks");

        assert!(
            report
                .checks
                .iter()
                .all(|check| check.id != CheckId::Release),
            "editor programs are updated with the editor: {report:#?}"
        );
        assert_eq!(find_check(&report, CheckId::Daemon).state, CheckState::Ok);
        assert_eq!(
            find_check(&report, CheckId::DaemonVersion).state,
            CheckState::Ok,
            "{report:#?}"
        );
        assert_eq!(find_check(&report, CheckId::Hook).state, CheckState::Ok);

        let features = find_check(&report, CheckId::Features);

        assert_eq!(features.state, CheckState::Warning);

        let fix = features.fix.clone().expect("the features check has a fix");
        let progress = doctor.record_progress();
        let report = doctor
            .editor
            .send(&ApplyFix { fix, context })
            .expect("the request is sent")
            .await
            .expect("the doctor applies the fix");

        assert_eq!(find_check(&report, CheckId::Features).state, CheckState::Ok);
        assert!(game.read_config().contains("Features = terminal-extension"));
        assert!(!progress.borrow().is_empty(), "the fix reports its steps");
    });
}

#[test]
fn should_refuse_to_update_the_daemon_that_runs_the_doctor() {
    run_local(|| async {
        let daemon = TestDaemon::start().await;
        let game = FakeGame::new(&daemon);
        let doctor = daemon.start_doctor().await;
        let failure = doctor
            .editor
            .send(&ApplyFix {
                fix: Fix::UpdateDaemon {
                    version: "9.0.0".to_owned(),
                },
                context: daemon.create_context(&game.folder),
            })
            .expect("the request is sent")
            .await
            .expect_err("the doctor refuses");

        assert!(
            matches!(failure, Error::Failure(DoctorFailure::Unavailable { .. })),
            "{failure:?}"
        );
    });
}

#[test]
fn should_describe_and_change_the_game_for_the_setup_page() {
    run_local(|| async {
        let daemon = TestDaemon::start().await;
        let game = FakeGame::new(&daemon);
        let doctor = daemon.start_doctor().await;
        let folder = Some(game.folder.display().to_string().into());
        let change = |change| ChangeGame {
            game: folder.clone(),
            change,
        };
        let status: StatusReport = doctor
            .editor
            .send(&DescribeGame {
                game: folder.clone(),
            })
            .expect("the request is sent")
            .await
            .expect("the doctor describes the game");

        assert_eq!(status.status.hook.as_deref(), Some("GreyHackMessageHook5"));

        let status = doctor
            .editor
            .send(&change(GameChange::SetPort { port: 7788 }))
            .expect("the request is sent")
            .await
            .expect("the doctor sets the port");

        assert_eq!(status.status.port, Some(7788));

        let progress = doctor.record_progress();
        let status = doctor
            .editor
            .send(&change(GameChange::RemoveHook))
            .expect("the request is sent")
            .await
            .expect("the doctor removes the hook");

        assert_eq!(status.status.hook, None);
        assert!(
            !game
                .folder
                .join("BepInEx/plugins/GreyHackMessageHook5.dll")
                .exists()
        );
        assert!(
            !progress.borrow().is_empty(),
            "the change reports its steps"
        );
    });
}

#[test]
fn should_fail_to_describe_a_folder_without_grey_hack() {
    run_local(|| async {
        let daemon = TestDaemon::start().await;
        let doctor = daemon.start_doctor().await;

        std::fs::create_dir_all(daemon.path("empty")).expect("the folder");

        let failure = doctor
            .editor
            .send(&DescribeGame {
                game: Some(daemon.path("empty").display().to_string().into()),
            })
            .expect("the request is sent")
            .await
            .expect_err("the doctor finds no game");

        assert!(
            matches!(failure, Error::Failure(DoctorFailure::Failure { .. })),
            "{failure:?}"
        );
    });
}
