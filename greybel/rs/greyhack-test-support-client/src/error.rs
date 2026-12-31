use std::time::Duration;

use duplex_core::ErrorCode;

#[derive(Debug, thiserror::Error)]
pub enum TestClientError {
    #[error("could not connect to {addr}: {source}")]
    Connection {
        addr: String,
        source: std::io::Error,
    },
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("connection closed")]
    Disconnection,
    #[error("the plugin refused the channel: {0:?}")]
    Refusal(ErrorCode),
    #[error(transparent)]
    Channel(#[from] duplex_transport::Error),
    #[error("didn't receive response within {}ms", .0.as_millis())]
    Timeout(Duration),
    #[error("unexpected response {0}")]
    UnexpectedResponse(&'static str),
    #[error("test bridge error: {0}")]
    Bridge(String),
}
