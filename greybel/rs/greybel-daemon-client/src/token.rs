use std::future::Future;
use std::io::ErrorKind;

use greybel_daemon_server::DaemonAccess;

use crate::ConnectFailure;

/// The daemon writes its token file before it listens, so a changed token on denial means it was replaced.
pub(crate) struct TokenHandshake<'a> {
    access: &'a DaemonAccess,
}

impl<'a> TokenHandshake<'a> {
    pub(crate) const fn new(access: &'a DaemonAccess) -> Self {
        Self { access }
    }

    /// The token file is read after connecting, so a port without a daemon isn't reported as a missing token file. A
    /// port that accepts the connection without a token file belongs to another program.
    pub(crate) async fn open<S, T, C, CF, O, OF>(
        &self,
        connect: C,
        open: O,
    ) -> Result<T, ConnectFailure>
    where
        C: Fn() -> CF,
        CF: Future<Output = Result<S, ConnectFailure>>,
        O: Fn(S, String) -> OF,
        OF: Future<Output = Result<T, ConnectFailure>>,
    {
        let stream = connect().await?;
        let token = self.read()?;

        match open(stream, token.clone()).await {
            Err(ConnectFailure::Denial { port, token_file }) => {
                let current = self.read()?;

                if current == token {
                    Err(ConnectFailure::Denial { port, token_file })
                } else {
                    open(connect().await?, current).await
                }
            }
            result => result,
        }
    }

    fn read(&self) -> Result<String, ConnectFailure> {
        self.access.read_token().map_err(|source| {
            if source.kind() == ErrorKind::NotFound {
                ConnectFailure::NotDaemon {
                    port: self.access.port,
                }
            } else {
                ConnectFailure::Token {
                    token_file: self.access.token_file.clone(),
                    source,
                }
            }
        })
    }
}

#[cfg(test)]
#[path = "tests/token.rs"]
mod tests;
