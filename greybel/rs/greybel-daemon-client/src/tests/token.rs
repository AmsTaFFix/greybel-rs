use std::cell::RefCell;
use std::path::PathBuf;

use greybel_test_support::TempFolder;
use greybel_test_support::future::block_on;

use super::*;

#[path = "support/token.rs"]
mod support;

use support::{PORT, connect, create_access_with_token, create_denial};

#[test]
fn should_open_again_with_the_token_of_a_daemon_that_replaced_the_previous_one() {
    let folder = TempFolder::new("greybel-token", [("daemon.token", "old\n")]);
    let access = create_access_with_token(&folder);
    let tokens = RefCell::new(Vec::new());
    let connection = block_on(
        TokenHandshake::new(&access).open(connect, |(), token: String| {
            tokens.borrow_mut().push(token.clone());

            let result = if token == "old" {
                std::fs::write(&access.token_file, "new").expect("the token file is written");

                Err(create_denial(&access))
            } else {
                Ok(token)
            };

            async move { result }
        }),
    );

    assert_eq!(connection.ok().as_deref(), Some("new"));
    assert_eq!(*tokens.borrow(), ["old", "new"]);
}

#[test]
fn should_report_a_denial_once_when_the_token_is_unchanged() {
    let folder = TempFolder::new("greybel-token", [("daemon.token", "same")]);
    let access = create_access_with_token(&folder);
    let attempts = RefCell::new(0);
    let connection: Result<(), ConnectFailure> =
        block_on(TokenHandshake::new(&access).open(connect, |(), _| {
            *attempts.borrow_mut() += 1;

            let result = Err(create_denial(&access));

            async move { result }
        }));

    assert!(
        matches!(connection, Err(ConnectFailure::Denial { .. })),
        "{connection:?}"
    );
    assert_eq!(*attempts.borrow(), 1);
}

#[test]
fn should_report_another_program_on_a_port_without_a_token_file() {
    let access = DaemonAccess {
        port: PORT,
        token_file: PathBuf::from("/nonexistent/greybel/daemon.token"),
    };
    let connection: Result<(), ConnectFailure> =
        block_on(TokenHandshake::new(&access).open(connect, |(), _| async { Ok(()) }));

    assert!(
        matches!(connection, Err(ConnectFailure::NotDaemon { port: PORT })),
        "{connection:?}"
    );
}

#[test]
fn should_report_a_token_file_that_cannot_be_read() {
    let folder = TempFolder::new("greybel-token", [("daemon.token/file", "")]);
    let access = create_access_with_token(&folder);
    let connection: Result<(), ConnectFailure> =
        block_on(TokenHandshake::new(&access).open(connect, |(), _| async { Ok(()) }));

    assert!(
        matches!(connection, Err(ConnectFailure::Token { .. })),
        "{connection:?}"
    );
}

#[test]
fn should_report_a_port_without_a_daemon_before_reading_the_token_file() {
    let access = DaemonAccess {
        port: PORT,
        token_file: PathBuf::from("/nonexistent/greybel/daemon.token"),
    };
    let connection: Result<(), ConnectFailure> = block_on(TokenHandshake::new(&access).open(
        || async { Err(ConnectFailure::Absent { port: PORT }) },
        |(), _| async { Ok(()) },
    ));

    assert!(
        matches!(connection, Err(ConnectFailure::Absent { .. })),
        "{connection:?}"
    );
}
