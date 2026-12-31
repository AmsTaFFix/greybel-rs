#![allow(unsafe_code)]

use std::io::{PipeWriter, Read as _};
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc;
use std::time::Duration;

use greybel_daemon_client::DaemonClient;
use greybel_daemon_server::DaemonAccess;
use greybel_test_support::port::PortProbe;
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

use crate::support::daemon::{TestDaemon, run_local};

fn mark_inheritable(writer: &PipeWriter) {
    // SAFETY: the handle is open; the flag only changes what children inherit.
    let status = unsafe {
        SetHandleInformation(
            writer.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    };

    assert_ne!(status, 0, "the pipe becomes inheritable");
}

#[test]
fn should_start_a_daemon_without_inheriting_handles_of_the_starting_program() {
    run_local(async {
        let (mut reader, writer) = std::io::pipe().expect("a pipe");
        let port = PortProbe::find();
        // A space, as in an account name with one, which the daemon's command line quotes.
        let folder = std::env::temp_dir().join(format!("greybel daemon {}", std::process::id()));

        std::fs::create_dir_all(&folder).expect("the token folder");

        let access = DaemonAccess {
            port,
            token_file: folder.join(format!("{port}.token")),
        };
        let command = TestDaemon::create_example_command(Duration::from_secs(5));

        mark_inheritable(&writer);

        let client = DaemonClient::connect_or_start(&access, &command)
            .await
            .expect("starts a daemon");
        let (sender, receiver) = mpsc::channel();

        drop(writer);
        // A thread, since the read waits as long as a daemon has the pipe open.
        std::thread::spawn(move || {
            let mut output = Vec::new();

            let _ = sender.send(reader.read_to_end(&mut output).map(|_| output));
        });

        let output = receiver.recv_timeout(Duration::from_secs(3));

        drop(client);

        assert!(
            matches!(output, Ok(Ok(ref output)) if output.is_empty()),
            "the pipe stays open while the daemon runs: {output:?}"
        );
    });
}
