mod memory;
mod postgres;

use std::future::Future;

use chrono::{DateTime, Utc};
pub use memory::MemoryStore;
pub use postgres::PostgresStore;
use uuid::Uuid;

use crate::workspace::Workspace;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRecord {
    pub id: Uuid,
    pub workspace: Workspace,
    pub creation_time: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveReport {
    pub record: WorkspaceRecord,
    pub is_new: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

pub trait WorkspaceStore: Clone + Send + Sync + 'static {
    fn save(
        &self,
        workspace: Workspace,
    ) -> impl Future<Output = Result<SaveReport, StoreError>> + Send;

    fn find(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<WorkspaceRecord>, StoreError>> + Send;

    fn check(&self) -> impl Future<Output = Result<(), StoreError>> + Send;
}
