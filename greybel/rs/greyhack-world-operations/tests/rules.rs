use greybel_test_support::local::run_local;

use crate::support::program::{
    ComputerCreateFolder, ComputerTouch, Failure, FileSetContent, FileSetOwner, NameKind, Outcome,
    Refusal, ScriptFailure,
};
use crate::support::server::create_notes;
use crate::support::{connect, create_server, player_name};

#[test]
fn should_refuse_a_new_name_the_program_did_not_check() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let home = format!("/home/{}", player_name());

        let touch_outcome = runtime
            .channel
            .send(&ComputerTouch {
                program: session.program,
                computer: session.shell,
                folder: home.as_str().into(),
                name: "bad name".into(),
            })
            .unwrap()
            .await;
        let create_outcome = runtime
            .channel
            .send(&ComputerCreateFolder {
                program: session.program,
                computer: session.shell,
                folder: home.as_str().into(),
                name: "a".repeat(129).into(),
            })
            .unwrap()
            .await;

        assert_eq!(
            (touch_outcome, create_outcome),
            (
                Ok(Outcome::Failure(Failure::Refusal(Refusal::InvalidName(
                    NameKind::File
                )))),
                Ok(Outcome::Failure(Failure::Refusal(Refusal::LongName))),
            )
        );
    });
}

#[test]
fn should_refuse_content_over_the_limit_the_program_did_not_check() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let file = create_notes(&runtime, &session).await;

        let write_outcome = runtime
            .channel
            .send(&FileSetContent {
                program: session.program,
                file,
                content: "a".repeat(160_001).into(),
            })
            .unwrap()
            .await;

        assert_eq!(
            write_outcome,
            Ok(Outcome::Failure(Failure::Refusal(Refusal::ContentTooLong)))
        );
    });
}

#[test]
fn should_fail_an_operation_whose_refusal_the_program_raises() {
    run_local(async {
        let server = create_server();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let file = create_notes(&runtime, &session).await;

        let change_outcome = runtime
            .channel
            .send(&FileSetOwner {
                program: session.program,
                file,
                owner: "not valid".into(),
                recursive: false,
            })
            .unwrap()
            .await;

        assert!(matches!(
            change_outcome,
            Err(duplex_transport::Error::Failure(
                ScriptFailure::InvalidArguments
            ))
        ));
    });
}
