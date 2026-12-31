use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{Io, NullIo, Stdout};
use greybel_runtime::protocol::{
    Environment, Exit, HookVersionNotice, Launch, LaunchFailure, LogMessage, ProfileReport,
    StopNotice,
};
use greybel_runtime_client::{RuntimeClient, RuntimeReport, RuntimeWorld};
use greybel_test_support::daemon::programs::TestProgramFolder;
use tokio::task::LocalSet;

#[derive(Default)]
struct ProfileRecorder {
    reports: RefCell<Vec<Vec<String>>>,
}

impl RuntimeReport for ProfileRecorder {
    fn stop(&self, _notice: StopNotice) {}

    fn log(&self, _message: &LogMessage<'_>) {}

    fn report_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn report_profile(&self, report: &ProfileReport<'_>) {
        self.reports.borrow_mut().push(
            report
                .functions
                .iter()
                .map(|function| function.name.clone())
                .collect(),
        );
    }
}

fn create_launch(entry: &Uri, profile: Option<u8>) -> Launch<'static> {
    Launch {
        entry: entry.to_string().into(),
        root: None,
        extensions: vec!["src".to_owned()].into(),
        environment: Environment::Mock {
            seed: "profile-test".into(),
            memory_limit: 1024,
            user: None,
        },
        debug: false,
        stop_on_entry: false,
        params: Vec::new().into(),
        variables: BTreeMap::new(),
        strict_mode: false,
        program_name: "profile-test".into(),
        disabled_syntax: None,
        multiline_strings: None,
        profile,
        game_capture: None,
        pausable: None,
        gui_reads: None,
        assets: None,
        terminal_size: None,
        features: None,
        pack: None,
        streaming: None,
        key_release_delay: None,
    }
}

fn create_io() -> Io {
    Io::new(Rc::new(NullIo), Rc::new(NullIo))
}

#[test]
fn should_receive_a_profile_from_a_real_runtime() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let entry = Uri::parse("file:///profile-main.src").expect("a source URI");
        let code = "inner = function\n  return 2\nend function\nouter = function\n  return inner() + inner()\nend function\nprint outer()";
        let documents = FsProvider::new(PathResolution::default()).with_memory(Arc::new(
            BTreeMap::from([(entry.clone(), code.to_owned())]),
        ));
        let report = Rc::new(ProfileRecorder::default());
        let client = RuntimeClient::start(
            &TestProgramFolder::instance().launcher(),
            &RuntimeWorld::Address(String::new()),
            None,
            create_io(),
            documents,
            report.clone(),
        )
        .await
        .expect("a runtime client");
        let exit = client
            .launch(&create_launch(
                &entry,
                Some(greybel_runtime::protocol::PROFILE_FUNCTIONS),
            ))
            .await
            .expect("a launched program");

        assert_eq!(exit, Exit::Completion);

        let reports = report.reports.borrow();

        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].iter().any(|name| name == "inner"), "{reports:?}");
        assert!(reports[0].iter().any(|name| name == "outer"), "{reports:?}");
        assert!(
            reports[0].iter().any(|name| name == "native print"),
            "{reports:?}"
        );
    });
}

#[test]
fn should_fail_a_launch_at_once_with_the_error_of_a_runtime_that_ends_during_its_start() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let address = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free port")
            .to_string();
        let entry = Uri::parse("file:///startup-end.src").expect("a source URI");
        let launcher = TestProgramFolder::instance().launcher();
        let start = Instant::now();
        let client = RuntimeClient::start(
            &launcher,
            &RuntimeWorld::Address(address.clone()),
            Some("startup-end"),
            create_io(),
            FsProvider::new(PathResolution::default()),
            Rc::new(ProfileRecorder::default()),
        )
        .await
        .expect("a runtime client");
        let exit = client.launch(&create_launch(&entry, None)).await;
        let duration = start.elapsed();
        let Err(LaunchFailure::Unreachable { message }) = exit else {
            panic!("the launch fails as unreachable: {exit:?}");
        };

        assert!(
            message.starts_with(&format!(
                "the runtime ended during its start\ngreybel-runtime exited with code 1\ngreybel-runtime log:\nerror: the world server at {address} is unreachable"
            )),
            "{message}"
        );
        assert!(duration < Duration::from_secs(10), "{duration:?}");
    });
}

#[test]
fn should_release_the_output_and_report_once_the_client_drops() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, async {
        let entry = Uri::parse("file:///release-main.src").expect("a source URI");
        let documents = FsProvider::new(PathResolution::default()).with_memory(Arc::new(
            BTreeMap::from([(entry.clone(), "print 1".to_owned())]),
        ));
        let output = Rc::new(NullIo);
        let report = Rc::new(ProfileRecorder::default());
        let client = RuntimeClient::start(
            &TestProgramFolder::instance().launcher(),
            &RuntimeWorld::Address(String::new()),
            None,
            Io::new(Rc::clone(&output) as Rc<dyn Stdout>, Rc::new(NullIo)),
            documents,
            report.clone(),
        )
        .await
        .expect("a runtime client");
        let exit = client
            .launch(&create_launch(&entry, None))
            .await
            .expect("a launched program");

        assert_eq!(exit, Exit::Completion);

        drop(client);

        assert_eq!(Rc::strong_count(&output), 1);
        assert_eq!(Rc::strong_count(&report), 1);
    });
}
