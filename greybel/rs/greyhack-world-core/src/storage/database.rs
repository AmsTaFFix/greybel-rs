use greyhack_world_storage::{Database as Base, Schema};
use turso::Connection;

/// Clones share one connection and its open transaction.
#[derive(Clone)]
pub struct Database {
    base: Base,
    pub conn: Connection,
}

impl std::fmt::Debug for Database {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Database")
    }
}

impl Database {
    pub async fn open_in_memory_with(schema: &Schema) -> turso::Result<Self> {
        Self::open_with(":memory:", schema).await
    }

    /// Web builds always use memory.
    pub async fn open_with(path: &str, schema: &Schema) -> turso::Result<Self> {
        let base = Base::open(path, schema).await?;
        let conn = base.connection().clone();

        Ok(Self { base, conn })
    }

    pub fn connection(&self) -> Connection {
        self.conn.clone()
    }

    /// Drops any uncommitted transaction left by an earlier cycle.
    pub async fn begin(&self) -> turso::Result<()> {
        self.base.begin().await
    }

    /// No-op without an open transaction; a failed commit drops it.
    pub async fn commit(&self) -> turso::Result<()> {
        self.base.commit().await
    }

    /// No-op without an open transaction.
    pub async fn rollback(&self) -> turso::Result<()> {
        self.base.rollback().await
    }

    pub fn is_in_transaction(&self) -> turso::Result<bool> {
        self.base.is_transaction_active()
    }

    /// `other` remains unchanged on error.
    pub async fn copy_into(&self, other: &Self) -> turso::Result<()> {
        self.base.copy_into(&other.base).await
    }
}
