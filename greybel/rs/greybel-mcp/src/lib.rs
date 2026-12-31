mod server;
pub mod skills;

use rmcp::ServiceExt as _;
pub use server::{RuntimeEnvironment, Server, ServerOptions, ToolSelection, Toolset};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("{0}")]
    Start(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("{0}")]
    Wait(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl Server {
    /// Requires a Tokio `LocalSet`.
    pub async fn serve_stdio(self) -> Result<(), ServeError> {
        let service = self
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|error| ServeError::Start(Box::new(error)))?;

        service
            .waiting()
            .await
            .map(|_| ())
            .map_err(|error| ServeError::Wait(Box::new(error)))
    }
}
