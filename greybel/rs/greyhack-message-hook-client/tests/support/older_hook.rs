use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpListener;

/// The message hook 3.0.0, which can't read the opening frame of a later duplex core and never replies to it.
pub struct OlderHook;

impl OlderHook {
    /// What the hook sends once a client connects: a batch of duplex core 1 with a `Listen` frame.
    const LISTEN: [u8; 14] = [
        0x0d, 0x01, 0x01, 0x00, 0x01, 0x47, 0x1c, 0xb6, 0xd0, 0x00, 0x00, 0x00, 0x00, 0x84,
    ];

    pub async fn start() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let port = listener.local_addr().expect("an address").port();

        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("a connection");

            socket
                .write_all(&Self::LISTEN)
                .await
                .expect("the hook listens");

            let _ = tokio::io::copy(&mut socket, &mut tokio::io::sink()).await;
        });

        port
    }
}
