use greyhack_world_core::Database;

use super::schema::build_world_schema;

pub trait WorldDatabase: Sized {
    async fn open_in_memory() -> turso::Result<Self>;

    /// Web builds use memory; other builds enable foreign keys and delete volatile program state on open.
    async fn open(path: &str) -> turso::Result<Self>;
}

impl WorldDatabase for Database {
    async fn open_in_memory() -> turso::Result<Self> {
        Self::open(":memory:").await
    }

    async fn open(path: &str) -> turso::Result<Self> {
        Self::open_with(path, &build_world_schema()).await
    }
}
