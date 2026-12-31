use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// Linux creates sockets close-on-exec (`SOCK_CLOEXEC`), but macOS has no such flag and marks them only after creating
/// them. A process that any thread starts in between inherits the probe's listener, which then outlives the probe and
/// accepts the connections meant for the test's daemon. A port that still accepts connections after the probe closed
/// its listener went to such a process, so the search skips it.
pub struct PortProbe;

impl PortProbe {
    const ATTEMPTS: usize = 16;
    const CONNECT_TIME: Duration = Duration::from_secs(1);

    #[must_use]
    pub fn find() -> u16 {
        (0..Self::ATTEMPTS)
            .find_map(|_| {
                let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                    .and_then(|listener| listener.local_addr())
                    .expect("a port is unused")
                    .port();

                (!Self::is_accepting(port)).then_some(port)
            })
            .expect("an unused port that no inherited listener accepts connections on")
    }

    fn is_accepting(port: u16) -> bool {
        TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            Self::CONNECT_TIME,
        )
        .is_ok()
    }
}
